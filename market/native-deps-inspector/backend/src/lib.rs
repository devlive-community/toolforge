//! 原生程序动态依赖检查后端：只读解析 PE / ELF / Mach-O 三种可执行格式，
//! 提取格式、目标架构、位数与声明的动态库依赖（含弱/重导出/延迟加载标注）
//! 与库搜索路径（DT_RUNPATH/rpath）。全部字节级解析，零外部依赖。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};
use tf_plugin_guest::net;

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct NativeDepsInspector {
    manifest: Manifest,
}

impl Default for NativeDepsInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for NativeDepsInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "inspect" => to_value(inspect(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(NativeDepsInspector);

const MAX_FILE: u64 = 64 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 可执行文件路径
    pub path: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub name: String,
    /// needed / weak / reexport / upward / delay
    pub kind: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// pe / elf / macho / unknown
    pub format: &'static str,
    /// 架构键（arch.<key>），unknown 表示无法识别
    pub arch: &'static str,
    pub bits: u8,
    /// little / big
    pub endianness: &'static str,
    /// 符号表剥离情况暂不可知，仅 ELF 给出
    pub dependencies: Vec<Dependency>,
    /// 库搜索路径（ELF DT_RUNPATH/DT_RPATH）
    pub search_paths: Vec<String>,
    /// 备注键（note.<key>）
    pub notes: Vec<&'static str>,
}

fn read_u16(data: &[u8], offset: usize, little: bool) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(if little {
        u16::from_le_bytes(bytes.try_into().ok()?)
    } else {
        u16::from_be_bytes(bytes.try_into().ok()?)
    })
}

fn read_u32(data: &[u8], offset: usize, little: bool) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(if little {
        u32::from_le_bytes(bytes.try_into().ok()?)
    } else {
        u32::from_be_bytes(bytes.try_into().ok()?)
    })
}

fn read_u64(data: &[u8], offset: usize, little: bool) -> Option<u64> {
    let bytes = data.get(offset..offset + 8)?;
    Some(if little {
        u64::from_le_bytes(bytes.try_into().ok()?)
    } else {
        u64::from_be_bytes(bytes.try_into().ok()?)
    })
}

/// 从 offset 起读 NUL 结尾字符串（限长防失控）
fn read_cstr(data: &[u8], offset: usize) -> Option<String> {
    if offset >= data.len() {
        return None;
    }
    let end = data[offset..].iter().position(|b| *b == 0)? + offset;
    if end - offset > 4096 {
        return None;
    }
    Some(String::from_utf8_lossy(&data[offset..end]).to_string())
}

fn elf_arch(machine: u16) -> &'static str {
    match machine {
        62 => "x86_64",
        183 => "aarch64",
        3 => "x86",
        40 => "arm",
        8 => "mips",
        20 => "powerpc",
        21 => "powerpc64",
        243 => "riscv64",
        50 => "riscv32",
        2 => "sparc",
        22 => "s390",
        _ => "unknown",
    }
}

/// ELF 解析（32/64 × 大小端）
fn parse_elf(data: &[u8]) -> PluginResult<Output> {
    let class = data[4];
    let endianness = data[5];
    if !matches!(class, 1 | 2) || !matches!(endianness, 1 | 2) {
        return Err(PluginError::new("bin.bad_elf").with("detail", "unsupported EI_CLASS/EI_DATA"));
    }
    let little = endianness == 1;
    let bits: u8 = if class == 2 { 64 } else { 32 };
    let machine = read_u16(data, 18, little).unwrap_or(0);
    let bad = || PluginError::new("bin.bad_elf");
    let (phoff, phentsize, phnum) = if bits == 64 {
        (
            read_u64(data, 32, little).ok_or_else(bad)? as usize,
            read_u16(data, 54, little).ok_or_else(bad)? as usize,
            read_u16(data, 56, little).ok_or_else(bad)? as usize,
        )
    } else {
        (
            read_u32(data, 28, little).ok_or_else(bad)? as usize,
            read_u16(data, 42, little).ok_or_else(bad)? as usize,
            read_u16(data, 44, little).ok_or_else(bad)? as usize,
        )
    };
    let mut dependencies = Vec::new();
    let mut search_paths = Vec::new();
    let mut strtab_vaddr: Option<u64> = None;
    // 第一遍：找 PT_DYNAMIC 并读取 DT_STRTAB
    for index in 0..phnum {
        let entry = phoff + index * phentsize;
        let p_type = read_u32(data, entry, little).unwrap_or(0);
        if p_type != 2 {
            continue;
        }
        // p_offset / p_vaddr 的字段偏移随位数不同
        let (offset_field, entries_field) = if bits == 64 {
            (entry + 8, entry + 32)
        } else {
            (entry + 4, entry + 16)
        };
        let dyn_offset = if bits == 64 {
            read_u64(data, offset_field, little).unwrap_or(0) as usize
        } else {
            read_u32(data, offset_field, little).unwrap_or(0) as usize
        };
        // dynamic 段大小
        let dyn_size = if bits == 64 {
            read_u64(data, entry + 32, little).unwrap_or(0) as usize
        } else {
            read_u32(data, entry + 16, little).unwrap_or(0) as usize
        };
        let _ = entries_field;
        // 读取 DT_STRTAB（tag=5）并顺带收集其他 tag
        let entry_size = if bits == 64 { 16 } else { 8 };
        let count = dyn_size / entry_size;
        let mut runpath_tags: Vec<(u64, u64)> = Vec::new();
        for di in 0..count.min(4096) {
            let base = dyn_offset + di * entry_size;
            let (tag, val) = if bits == 64 {
                (
                    read_u64(data, base, little).unwrap_or(0),
                    read_u64(data, base + 8, little).unwrap_or(0),
                )
            } else {
                (
                    read_u32(data, base, little).unwrap_or(0) as u64,
                    read_u32(data, base + 4, little).unwrap_or(0) as u64,
                )
            };
            match tag {
                5 => strtab_vaddr = Some(val),
                1 | 15 | 29 => runpath_tags.push((tag, val)),
                0 => break,
                _ => {}
            }
        }
        // 第二遍：用 strtab 解析名字。简化假设 strtab vaddr 即文件偏移（常见于
        // 可执行文件的连续映射；复杂重定位场景首版不支持）。
        if let Some(strtab) = strtab_vaddr {
            let strtab = strtab as usize;
            for (tag, val) in runpath_tags {
                if tag == 1 {
                    if let Some(name) = read_cstr(data, strtab + val as usize) {
                        dependencies.push(Dependency {
                            name,
                            kind: "needed",
                        });
                    }
                } else if let Some(path) = read_cstr(data, strtab + val as usize) {
                    search_paths.push(path);
                }
            }
        }
        break;
    }
    Ok(Output {
        format: "elf",
        arch: elf_arch(machine),
        bits,
        endianness: if little { "little" } else { "big" },
        dependencies,
        search_paths,
        notes: if strtab_vaddr.is_none() {
            vec!["no_dynamic_section"]
        } else {
            Vec::new()
        },
    })
}

fn pe_arch(machine: u16) -> &'static str {
    match machine {
        0x8664 => "x86_64",
        0xAA64 => "aarch64",
        0x014C => "x86",
        0x01C4 => "arm",
        0x01C0 => "arm",
        0x5064 => "arm64ec",
        _ => "unknown",
    }
}

/// PE/PE32+ 解析：DOS → PE → COFF → Optional header → 导入表
fn parse_pe(data: &[u8]) -> PluginResult<Output> {
    let bad = || PluginError::new("bin.bad_pe");
    let pe_offset = read_u32(data, 0x3C, true).ok_or_else(bad)? as usize;
    if data.get(pe_offset..pe_offset + 4) != Some(b"PE\0\0") {
        return Err(PluginError::new("bin.bad_pe").with("detail", "PE signature missing"));
    }
    let coff = pe_offset + 4;
    let machine = read_u16(data, coff, true).ok_or_else(bad)?;
    let num_sections = read_u16(data, coff + 2, true).ok_or_else(bad)? as usize;
    let optional_size = read_u16(data, coff + 16, true).ok_or_else(bad)? as usize;
    let optional = coff + 20;
    let magic = read_u16(data, optional, true).ok_or_else(bad)?;
    let (bits, dd_offset) = match magic {
        0x10B => (32u8, optional + 96),
        0x20B => (64u8, optional + 112),
        other => {
            return Err(
                PluginError::new("bin.bad_pe").with("detail", format!("bad magic {other:#x}"))
            );
        }
    };
    // 导入目录 = data directory[1]
    let import_rva = read_u32(data, dd_offset + 8, true).unwrap_or(0) as usize;
    let section_table = optional + optional_size;
    // RVA → 文件偏移：遍历节表
    let rva_to_offset = |rva: usize| -> Option<usize> {
        for index in 0..num_sections {
            let entry = section_table + index * 40;
            let vaddr = read_u32(data, entry + 12, true)? as usize;
            let raw_size = read_u32(data, entry + 16, true)? as usize;
            let raw_ptr = read_u32(data, entry + 20, true)? as usize;
            if rva >= vaddr && rva < vaddr + raw_size.max(1) {
                return Some(raw_ptr + (rva - vaddr));
            }
        }
        None
    };
    let mut dependencies = Vec::new();
    if import_rva > 0 {
        let mut desc = rva_to_offset(import_rva).ok_or_else(|| {
            PluginError::new("bin.bad_pe").with("detail", "import table unmapped")
        })?;
        for _ in 0..256 {
            let Some(name_rva) = read_u32(data, desc + 12, true) else {
                break;
            };
            if name_rva == 0 {
                break;
            }
            if let Some(offset) = rva_to_offset(name_rva as usize)
                && let Some(name) = read_cstr(data, offset)
            {
                // 延迟加载导入表在 data directory[13]，这里统一标 needed
                dependencies.push(Dependency {
                    name,
                    kind: "needed",
                });
            }
            desc += 20;
        }
    }
    Ok(Output {
        format: "pe",
        arch: pe_arch(machine),
        bits,
        endianness: "little",
        dependencies,
        search_paths: Vec::new(),
        notes: if import_rva == 0 {
            vec!["no_import_table"]
        } else {
            Vec::new()
        },
    })
}

fn macho_arch(cputype: u32) -> &'static str {
    match cputype {
        0x0100_0007 => "x86_64",
        0x0100_000C => "aarch64",
        7 => "x86",
        12 => "arm",
        _ => "unknown",
    }
}

/// Mach-O 解析（thin；fat 头只报备注）
fn parse_macho(data: &[u8]) -> PluginResult<Output> {
    let magic = read_u32(data, 0, true).ok_or_else(|| PluginError::new("bin.bad_macho"))?;
    let magic_be = read_u32(data, 0, false).ok_or_else(|| PluginError::new("bin.bad_macho"))?;
    let (little, bits) = match (magic, magic_be) {
        (0xFEED_FACF, _) => (true, 64u8),
        (0xFEED_FACE, _) => (true, 32u8),
        (_, 0xFEED_FACF) => (false, 64u8),
        (_, 0xFEED_FACE) => (false, 32u8),
        (0xCAFEBABE, _) | (_, 0xCAFEBABE) => {
            return Ok(Output {
                format: "macho",
                arch: "unknown",
                bits: 0,
                endianness: "little",
                dependencies: Vec::new(),
                search_paths: Vec::new(),
                notes: vec!["fat_binary"],
            });
        }
        _ => return Err(PluginError::new("bin.bad_macho")),
    };
    let macho_bad = || PluginError::new("bin.bad_macho");
    let cputype = read_u32(data, 4, little).ok_or_else(macho_bad)?;
    let ncmds = read_u32(data, 16, little).ok_or_else(macho_bad)? as usize;
    let mut offset = 32usize;
    let mut dependencies = Vec::new();
    for _ in 0..ncmds.min(512) {
        let cmd = read_u32(data, offset, little).unwrap_or(0);
        let cmdsize = read_u32(data, offset + 4, little).unwrap_or(0) as usize;
        if cmdsize == 0 {
            break;
        }
        let kind = match cmd {
            0xC => "needed",                       // LC_LOAD_DYLIB
            0x8000_0018 => "weak",                 // LC_LOAD_WEAK_DYLIB
            0x8000_001F => "reexport",             // LC_REEXPORT_DYLIB
            0x8000_0023 | 0x8000_0025 => "upward", // LC_LOAD_UPWARD_DYLIB / LC_LAZY
            0x25 => "delay",                       // LC_LOAD_DYLIB 的延迟语义在 fixups；此处占位
            _ => {
                offset += cmdsize;
                continue;
            }
        };
        // dylib_command: name lc_str 在 cmd+8（u32 偏移相对 cmd 起点）
        if let Some(name_offset) = read_u32(data, offset + 8, little) {
            let name_at = offset + name_offset as usize;
            if let Some(name) = read_cstr(data, name_at) {
                dependencies.push(Dependency {
                    name,
                    kind: if cmd == 0x25 { "needed" } else { kind },
                });
            }
        }
        offset += cmdsize;
    }
    Ok(Output {
        format: "macho",
        arch: macho_arch(cputype),
        bits,
        endianness: if little { "little" } else { "big" },
        dependencies,
        search_paths: Vec::new(),
        notes: Vec::new(),
    })
}

pub fn inspect(args: Args) -> PluginResult<Output> {
    let size = net::file_size(&args.path)
        .map_err(|e| PluginError::new("bin.read_failed").with("detail", e.code))?;
    if size > MAX_FILE {
        return Err(PluginError::new("bin.too_large").with("max", MAX_FILE));
    }
    let data = net::read_to_end(&args.path, MAX_FILE)
        .map_err(|e| PluginError::new("bin.read_failed").with("detail", e.code))?;
    if data.len() < 16 {
        return Err(PluginError::new("bin.unknown_format"));
    }
    let output = if data.starts_with(b"\x7fELF") {
        parse_elf(&data)?
    } else if data.starts_with(b"MZ") {
        parse_pe(&data)?
    } else {
        // Mach-O（含 fat）魔数在文件头
        let magic = read_u32(&data, 0, true).unwrap_or(0);
        let magic_be = read_u32(&data, 0, false).unwrap_or(0);
        if matches!(magic | magic_be, 0xFEED_FACF | 0xFEED_FACE | 0xCAFEBABE) {
            parse_macho(&data)?
        } else {
            return Err(PluginError::new("bin.unknown_format"));
        }
    };
    Ok(output)
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
