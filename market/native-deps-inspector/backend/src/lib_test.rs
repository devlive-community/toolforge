use super::*;
use serde_json::json;

/// 最小 ELF64 LE：PT_DYNAMIC + DT_NEEDED + DT_RUNPATH + DT_STRTAB
fn build_elf64() -> Vec<u8> {
    let mut data = vec![0u8; 256];
    data[0..4].copy_from_slice(b"\x7fELF");
    data[4] = 2; // 64-bit
    data[5] = 1; // little endian
    data[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    data[18..20].copy_from_slice(&62u16.to_le_bytes()); // x86-64
    data[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
    data[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
    data[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum
    // program header @64
    data[64..68].copy_from_slice(&2u32.to_le_bytes()); // PT_DYNAMIC
    data[72..80].copy_from_slice(&128u64.to_le_bytes()); // p_offset
    data[96..104].copy_from_slice(&64u64.to_le_bytes()); // p_filesz（4 项×16）
    // dynamic entries @128
    data[128..136].copy_from_slice(&1u64.to_le_bytes()); // DT_NEEDED
    data[136..144].copy_from_slice(&1u64.to_le_bytes()); // strtab offset 1
    data[144..152].copy_from_slice(&5u64.to_le_bytes()); // DT_STRTAB
    data[152..160].copy_from_slice(&192u64.to_le_bytes());
    data[160..168].copy_from_slice(&29u64.to_le_bytes()); // DT_RUNPATH
    data[168..176].copy_from_slice(&11u64.to_le_bytes());
    // DT_NULL 隐式（全零）
    // strtab @192
    let strtab = b"\0libfoo.so\0/opt/lib\0";
    data[192..192 + strtab.len()].copy_from_slice(strtab);
    data
}

/// 最小 PE32+：一个节 + 一个导入项（foo.dll）+ 终结项
fn build_pe() -> Vec<u8> {
    let mut data = vec![0u8; 1024];
    data[0..2].copy_from_slice(b"MZ");
    data[0x3C..0x40].copy_from_slice(&64u32.to_le_bytes()); // e_lfanew
    data[64..68].copy_from_slice(b"PE\0\0");
    // COFF @68
    data[68..70].copy_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    data[70..72].copy_from_slice(&1u16.to_le_bytes()); // 1 section
    data[84..86].copy_from_slice(&240u16.to_le_bytes()); // SizeOfOptionalHeader
    // Optional header @88
    data[88..90].copy_from_slice(&0x20Bu16.to_le_bytes()); // PE32+
    // data directories @200；dir[1] = import table @208
    data[208..212].copy_from_slice(&4096u32.to_le_bytes()); // import RVA
    data[212..216].copy_from_slice(&40u32.to_le_bytes()); // size
    // section table @328
    data[328 + 12..328 + 16].copy_from_slice(&4096u32.to_le_bytes()); // VirtualAddress
    data[328 + 16..328 + 20].copy_from_slice(&4096u32.to_le_bytes()); // SizeOfRawData
    data[328 + 20..328 + 24].copy_from_slice(&512u32.to_le_bytes()); // PointerToRawData
    // import descriptors @512（文件偏移 = RVA 4096）
    data[512 + 12..512 + 16].copy_from_slice(&4224u32.to_le_bytes()); // Name RVA
    // 第二个描述符（@532）全零 → 终结
    // 名字 @RVA 4224 → 文件偏移 640
    data[640..648].copy_from_slice(b"foo.dll\0");
    data
}

/// 最小 Mach-O 64 LE：一个 LC_LOAD_DYLIB
fn build_macho() -> Vec<u8> {
    let mut data = vec![0u8; 128];
    data[0..4].copy_from_slice(&0xFEEDFACFu32.to_le_bytes());
    data[4..8].copy_from_slice(&0x0100_0007u32.to_le_bytes()); // x86_64
    data[16..20].copy_from_slice(&1u32.to_le_bytes()); // ncmds
    // LC_LOAD_DYLIB @32
    data[32..36].copy_from_slice(&0xCu32.to_le_bytes());
    data[36..40].copy_from_slice(&48u32.to_le_bytes()); // cmdsize
    data[40..44].copy_from_slice(&24u32.to_le_bytes()); // name offset within cmd
    data[56..69].copy_from_slice(b"libfoo.dylib\0");
    data
}

#[test]
fn elf64_dependencies_and_runpath() {
    let out = parse_elf(&build_elf64()).unwrap();
    assert_eq!(out.format, "elf");
    assert_eq!(out.arch, "x86_64");
    assert_eq!(out.bits, 64);
    assert_eq!(out.endianness, "little");
    assert_eq!(out.dependencies.len(), 1);
    assert_eq!(out.dependencies[0].name, "libfoo.so");
    assert_eq!(out.dependencies[0].kind, "needed");
    assert_eq!(out.search_paths, vec!["/opt/lib"]);
}

#[test]
fn pe_imports_resolved_through_section_mapping() {
    let out = parse_pe(&build_pe()).unwrap();
    assert_eq!(out.format, "pe");
    assert_eq!(out.arch, "x86_64");
    assert_eq!(out.bits, 64);
    assert_eq!(out.dependencies.len(), 1);
    assert_eq!(out.dependencies[0].name, "foo.dll");
    assert_eq!(out.dependencies[0].kind, "needed");
}

#[test]
fn macho_load_dylib_detected() {
    let out = parse_macho(&build_macho()).unwrap();
    assert_eq!(out.format, "macho");
    assert_eq!(out.arch, "x86_64");
    assert_eq!(out.bits, 64);
    assert_eq!(out.dependencies.len(), 1);
    assert_eq!(out.dependencies[0].name, "libfoo.dylib");
    assert_eq!(out.dependencies[0].kind, "needed");
}

#[test]
fn fat_binary_reported_with_note() {
    let mut data = vec![0u8; 32];
    data[0..4].copy_from_slice(&0xCAFEBABEu32.to_le_bytes());
    let out = parse_macho(&data).unwrap();
    assert_eq!(out.format, "macho");
    assert!(out.notes.contains(&"fat_binary"));
}

#[test]
fn format_detection_by_magic() {
    assert!(build_elf64().starts_with(b"\x7fELF"));
    assert!(build_pe().starts_with(b"MZ"));
    assert!(build_macho().starts_with(&0xFEEDFACFu32.to_le_bytes()));
}

#[test]
fn u16_u32_u64_readers() {
    let data = [0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
    assert_eq!(read_u16(&data, 0, true), Some(0x0201));
    assert_eq!(read_u16(&data, 0, false), Some(0x0102));
    assert_eq!(read_u32(&data, 0, true), Some(0x0403_0201));
    assert_eq!(read_u64(&data, 0, true), Some(0x0807_0605_0403_0201));
    assert_eq!(read_u16(&data, 7, true), None);
}

#[test]
fn read_cstr_stops_at_nul() {
    let data = b"abc\0def\0".to_vec();
    assert_eq!(read_cstr(&data, 0), Some("abc".into()));
    assert_eq!(read_cstr(&data, 4), Some("def".into()));
    assert_eq!(read_cstr(&data, 100), None);
}

#[test]
fn dispatches_via_plugin() {
    let tool = NativeDepsInspector::default();
    assert_eq!(
        tool.call("inspect", json!({"path": "/nonexistent"}))
            .unwrap_err()
            .code,
        "bin.read_failed"
    );
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&NativeDepsInspector::default())
            .unwrap();
    assert_eq!(checked, 1);
}
