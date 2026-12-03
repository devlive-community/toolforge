//! 文件权限检查后端：chmod 八进制 ↔ 符号表示互转、逐位解释与风险标记
//! （setuid/setgid/sticky、组/其他可写等）。沙箱内纯计算，不读取文件系统。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct FilePermissionInspector {
    manifest: Manifest,
}

impl Default for FilePermissionInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for FilePermissionInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "convert" => to_value(convert(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(FilePermissionInspector);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 输入（八进制如 640/4755，或符号如 u=rwx,g=rx,o=r / a+x）
    pub input: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Triad {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Special {
    pub setuid: bool,
    pub setgid: bool,
    pub sticky: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// 归一化八进制（4 位，如 0755 / 4755）
    pub octal: String,
    /// 9 位权限符号（rwxr-xr-x），不含文件类型位
    pub symbolic: String,
    /// 含特殊位的完整符号（如 u=rwxs,g=rx,o=rx）
    pub symbolic_full: String,
    pub owner: Triad,
    pub group: Triad,
    pub other: Triad,
    pub special: Special,
    /// 风险键列表（risk.<key>）
    pub risks: Vec<&'static str>,
    /// 常规内容的建议权限（文件 0644 / 目录 0755 语义下的最接近值）
    pub suggestion: String,
}

fn triad(bits: u32) -> Triad {
    Triad {
        read: bits & 4 != 0,
        write: bits & 2 != 0,
        execute: bits & 1 != 0,
    }
}

/// 三元组 → rwx-（执行位遇 setuid/setgid/sticky 时输出 s/S/t/T）
fn triad_text(triad: &Triad, special_flag: char) -> String {
    let mut text = String::with_capacity(3);
    text.push(if triad.read { 'r' } else { '-' });
    text.push(if triad.write { 'w' } else { '-' });
    if triad.execute {
        text.push(if special_flag == 's' || special_flag == 't' {
            special_flag
        } else {
            'x'
        });
    } else if special_flag != '-' {
        text.push(special_flag.to_ascii_uppercase());
    } else {
        text.push('-');
    }
    text
}

fn parse_octal(text: &str) -> PluginResult<u32> {
    let trimmed = text.trim();
    if !matches!(trimmed.len(), 3..=4) || !trimmed.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(PluginError::new("perm.bad_octal").with("input", text));
    }
    u32::from_str_radix(trimmed, 8)
        .map_err(|_| PluginError::new("perm.bad_octal").with("input", text))
}

/// 解析符号表达式："u=rwx,g=rx,o=r"、"a+x"、"go-w"、"u+s"、"o+t"
/// 返回（who 位掩码, op, rwx 位掩码, 特殊位掩码, op 应用于特殊位）
fn parse_symbolic(text: &str) -> PluginResult<Vec<(u32, char, u32, u32)>> {
    let mut clauses = Vec::new();
    for clause in text.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        let (who_text, rest) = clause.split_at(
            clause
                .find(|c| "+-=".contains(c))
                .ok_or_else(|| PluginError::new("perm.bad_symbolic").with("input", text))?,
        );
        let who = who_text
            .chars()
            .try_fold(0u32, |acc, c| match c {
                'u' => Ok(acc | 0o100),
                'g' => Ok(acc | 0o010),
                'o' => Ok(acc | 0o001),
                'a' => Ok(0o111),
                _ => Err(PluginError::new("perm.bad_symbolic").with("input", text)),
            })
            .map(|acc| {
                if acc == 0 {
                    // chmod 约定：省略 who 视为 a
                    0o111
                } else {
                    acc
                }
            })?;
        let mut chars = rest.chars();
        let op = chars
            .next()
            .filter(|c| "+-=".contains(*c))
            .ok_or_else(|| PluginError::new("perm.bad_symbolic").with("input", text))?;
        let mut perms = 0u32;
        let mut special = 0u32;
        for c in chars {
            match c {
                'r' => perms |= 4,
                'w' => perms |= 2,
                'x' => perms |= 1,
                's' => special |= 0o100,
                't' => special |= 0o001,
                _ => return Err(PluginError::new("perm.bad_symbolic").with("input", text)),
            }
        }
        if perms == 0 && special == 0 && op != '=' {
            return Err(PluginError::new("perm.bad_symbolic").with("input", text));
        }
        clauses.push((who, op, perms, special));
    }
    if clauses.is_empty() {
        return Err(PluginError::new("perm.bad_symbolic").with("input", text));
    }
    Ok(clauses)
}

/// 对基准 mode 应用符号子句（与 chmod 语义一致）
fn apply_symbolic(base: u32, clauses: &[(u32, char, u32, u32)]) -> u32 {
    let mut mode = base;
    for &(who, op, perms, special) in clauses {
        for shift in [6u32, 3, 0] {
            // 类位与移位对应：u→6（0o100）、g→3（0o010）、o→0（0o001）
            let class_bit = match shift {
                6 => 0o100,
                3 => 0o010,
                _ => 0o001,
            };
            if who & class_bit == 0 {
                continue;
            }
            let class_mask = 0o7 << shift;
            let shifted = perms << shift;
            match op {
                '+' => mode |= shifted,
                '-' => mode &= !shifted,
                '=' => mode = (mode & !class_mask) | shifted,
                _ => {}
            }
        }
        // 特殊位按类映射：u+s→setuid(0o4000)、g+s→setgid(0o2000)、o+t→sticky(0o1000)
        if special & 0o100 != 0 && who & 0o100 != 0 {
            match op {
                '+' => mode |= 0o4000,
                '-' => mode &= !0o4000,
                _ => {}
            }
        }
        if special & 0o100 != 0 && who & 0o010 != 0 {
            match op {
                '+' => mode |= 0o2000,
                '-' => mode &= !0o2000,
                _ => {}
            }
        }
        if special & 0o001 != 0 && who & 0o001 != 0 {
            match op {
                '+' => mode |= 0o1000,
                '-' => mode &= !0o1000,
                _ => {}
            }
        }
    }
    mode & 0o7777
}

pub fn convert(args: Args) -> PluginResult<Output> {
    let input = args.input.trim();
    if input.is_empty() {
        return Err(PluginError::new("perm.empty_input"));
    }
    let looks_octal = input.chars().all(|c| ('0'..='7').contains(&c)) && input.len() <= 4;
    let mode = if looks_octal {
        parse_octal(input)?
    } else {
        apply_symbolic(0, &parse_symbolic(input)?)
    };
    let owner = triad((mode >> 6) & 0o7);
    let group = triad((mode >> 3) & 0o7);
    let other = triad(mode & 0o7);
    let special = Special {
        setuid: mode & 0o4000 != 0,
        setgid: mode & 0o2000 != 0,
        sticky: mode & 0o1000 != 0,
    };
    let mut symbolic = String::with_capacity(9);
    symbolic.push_str(&triad_text(&owner, if special.setuid { 's' } else { '-' }));
    symbolic.push_str(&triad_text(&group, if special.setgid { 's' } else { '-' }));
    symbolic.push_str(&triad_text(&other, if special.sticky { 't' } else { '-' }));
    // 完整符号（chmod 赋值语法，按类逐一给出）
    let triad_eq = |t: &Triad, flag: char| -> String {
        let mut s = String::from("=");
        if t.read {
            s.push('r');
        }
        if t.write {
            s.push('w');
        }
        if t.execute {
            s.push('x');
        }
        if flag != '-' {
            s.push(flag);
        }
        if s.len() == 1 {
            s.push('-');
        }
        s
    };
    let symbolic_full = format!(
        "u{},g{},o{}",
        triad_eq(&owner, if special.setuid { 's' } else { '-' }),
        triad_eq(&group, if special.setgid { 's' } else { '-' }),
        triad_eq(&other, if special.sticky { 't' } else { '-' }),
    );
    let mut risks = Vec::new();
    if other.write {
        risks.push("world_writable");
    }
    if group.write {
        risks.push("group_writable");
    }
    if special.setuid {
        risks.push("setuid");
    }
    if special.setgid {
        risks.push("setgid");
    }
    if other.execute && (owner.execute || group.execute) && !other.read {
        risks.push("exec_without_read");
    }
    // 常规建议：可执行内容 0755，其余数据 0644（保留特殊位）
    let suggestion = if owner.execute {
        format!("{:04o}", (mode & 0o7000) | 0o755)
    } else {
        format!("{:04o}", (mode & 0o7000) | 0o644)
    };
    Ok(Output {
        octal: format!("{:04o}", mode),
        symbolic,
        symbolic_full,
        owner,
        group,
        other,
        special,
        risks,
        suggestion,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
