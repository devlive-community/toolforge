//! 插件 manifest 检查：minAppVersion 必须是 `x.y.z`；新增或递增过版本的插件必须声明 minAppVersion，
//! 并为每个函数写明 CLI / Agent 接口（声明或 false）。已写的接口声明总是严格校验。
//!
//! 「递增过版本」以最近的 v* 标签为基准；取不到标签（例如浅克隆）时只检查格式。

use std::path::Path;

use regex::Regex;
use serde_json::Value;

use crate::interfaces::{self, Plugin};
use crate::notes::git;
use crate::rules::Violation;

const MANIFEST_ROOTS: &[&str] = &["plugins", "market"];

/// 接口声明规则生效（2026-10-22）前已开发、尚未递增的插件：在这些版本上暂不要求接口声明。
/// 下次递增版本时必须补齐，并从这里删除对应条目
const UNDECLARED_ALLOWED: &[(&str, &str)] = &[
    ("market/electricity-cost", "0.1.0"),
    ("market/http-cache", "0.1.0"),
];

/// 与基准相比插件的状态
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Baseline<'a> {
    /// 没有可比较的基准
    Unknown,
    /// 基准中不存在，属于新增插件
    Missing,
    /// 基准中的 version
    Version(&'a str),
}

pub fn valid_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

impl Baseline<'_> {
    /// 插件相对基准是新增或递增过版本
    pub fn changed(self, manifest: &Value) -> bool {
        match self {
            Self::Unknown => false,
            Self::Missing => true,
            Self::Version(base) => manifest.get("version").and_then(Value::as_str) != Some(base),
        }
    }
}

/// 检查一份 manifest 的 minAppVersion；baseline 为基准中的状态
pub fn check(relative: &str, manifest: &Value, baseline: Baseline<'_>) -> Option<Violation> {
    let location = |line: usize| format!("{relative}:{line}");
    match manifest.get("minAppVersion") {
        Some(Value::String(min)) if valid_version(min) => None,
        Some(other) => Some(Violation {
            rule: "plugin-min-app-version",
            message: format!("minAppVersion must be a plain x.y.z version, found {other}"),
            location: location(1),
        }),
        None => baseline.changed(manifest).then(|| Violation {
            rule: "plugin-min-app-version",
            message: "new or updated plugins must declare minAppVersion".to_owned(),
            location: location(1),
        }),
    }
}

/// 是否要求每个函数都写明接口声明
pub fn require_interfaces(slug_path: &str, manifest: &Value, baseline: Baseline<'_>) -> bool {
    let version = manifest.get("version").and_then(Value::as_str);
    baseline.changed(manifest)
        && !UNDECLARED_ALLOWED
            .iter()
            .any(|(path, allowed)| *path == slug_path && version == Some(*allowed))
}

/// manifest.accent 可用的图标底色；与 ui tokens.css 的 tile-*、桌面端 accentTiles 一一对应，
/// 未知取值在界面上会回退成绿色
pub const ACCENTS: &[&str] = &[
    "violet", "purple", "indigo", "blue", "sky", "cyan", "teal", "emerald", "green", "lime",
    "yellow", "amber", "orange", "red", "rose", "pink", "brown", "gray",
];

/// accent 不在可用颜色中
pub fn check_accent(relative: &str, manifest: &Value) -> Option<Violation> {
    let accent = manifest.get("accent")?.as_str().unwrap_or_default();
    (!ACCENTS.contains(&accent)).then(|| Violation {
        rule: "plugin-accent",
        message: format!(
            "accent `{accent}` has no tile color; use one of: {}",
            ACCENTS.join(", ")
        ),
        location: format!("{relative}:1"),
    })
}

/// 插件图标必须是 24×24、currentColor 描边的线性图标：界面把它画在 accent 底色上，
/// 官网用作蒙版；自带底色或固定颜色的图标会在两处都显示错误
pub fn check_icon(relative: &str, svg: &str) -> Option<Violation> {
    let problem = if !svg.contains(r#"viewBox="0 0 24 24""#) {
        "icon must use viewBox=\"0 0 24 24\""
    } else if !svg.contains(r#"stroke="currentColor""#) {
        "icon must draw with stroke=\"currentColor\""
    } else if svg.contains("fill=\"#") || svg.contains("stroke=\"#") || svg.contains("rgb(") {
        "icon must not hard-code colors; the tile supplies the background"
    } else {
        return None;
    };
    Some(Violation {
        rule: "plugin-icon",
        message: problem.to_owned(),
        location: format!("{relative}:1"),
    })
}

/// 在线插件后端调用宿主能力所需的权限：(权限, 匹配调用的正则)。
/// 宿主只按 manifest 声明放行，漏写时每次调用都会被拒绝
const CAPABILITIES: &[(&str, &str)] = &[
    (
        "fs:user-selected",
        r"net::(read_to_end|read_file|write_file|file_size)\b|tf_plugin_guest::net::\{[^}]*\b(read_to_end|read_file|write_file|file_size)\b",
    ),
    (
        "network",
        r"net::(send|Stream|Callback)\b|tf_plugin_guest::net::\{[^}]*\b(send|Stream|Callback)\b",
    ),
];

/// 一段后端源码用到、需要在 manifest 中声明的权限
pub fn required_permissions(source: &str) -> Vec<&'static str> {
    CAPABILITIES
        .iter()
        .filter(|(_, pattern)| Regex::new(pattern).expect("valid pattern").is_match(source))
        .map(|(permission, _)| *permission)
        .collect()
}

/// 在线插件后端（不含测试文件）用到了宿主能力却没有声明对应权限
fn permission_violations(root: &Path, slug_path: &str, manifest: &Value) -> Vec<Violation> {
    let declared: Vec<&str> = manifest
        .get("permissions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut needed: Vec<(&'static str, String)> = Vec::new();
    let sources = walkdir::WalkDir::new(root.join(slug_path).join("backend/src"))
        .into_iter()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy();
            name.ends_with(".rs") && !name.ends_with("_test.rs")
        });
    for entry in sources {
        let Ok(source) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        for permission in required_permissions(&source) {
            if !declared.contains(&permission) && !needed.iter().any(|(p, _)| *p == permission) {
                let file = entry
                    .path()
                    .strip_prefix(root)
                    .unwrap_or(entry.path())
                    .to_string_lossy()
                    .replace('\\', "/");
                needed.push((permission, file));
            }
        }
    }
    needed
        .into_iter()
        .map(|(permission, file)| Violation {
            rule: "plugin-permission",
            message: format!(
                "{file} uses a host capability that needs the `{permission}` permission"
            ),
            location: format!("{slug_path}/manifest.json:1"),
        })
        .collect()
}

/// 读取插件声明的各语言包（locales/<语言>.json）
fn locales(dir: &Path, manifest: &Value) -> Vec<(String, Value)> {
    manifest
        .get("locales")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|locale| {
            let messages = std::fs::read_to_string(dir.join(format!("locales/{locale}.json")))
                .ok()
                .and_then(|raw| serde_json::from_str(&raw).ok())
                .unwrap_or(Value::Null);
            (locale.to_owned(), messages)
        })
        .collect()
}

pub fn scan(root: &Path) -> Vec<Violation> {
    let tag = git(root, &["describe", "--tags", "--abbrev=0", "--match", "v*"]).ok();
    if tag.is_none() {
        println!("  no v* tag found; checking minAppVersion format only");
    }
    let mut violations = Vec::new();
    for base in MANIFEST_ROOTS {
        let Ok(entries) = std::fs::read_dir(root.join(base)) else {
            continue;
        };
        let mut slugs: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().join("manifest.json").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        slugs.sort();
        for slug in slugs {
            let relative = format!("{base}/{slug}/manifest.json");
            let Ok(content) = std::fs::read_to_string(root.join(&relative)) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_str::<Value>(&content) else {
                violations.push(Violation {
                    rule: "plugin-manifest",
                    message: "manifest.json is not valid JSON".to_owned(),
                    location: format!("{relative}:1"),
                });
                continue;
            };
            let previous = tag.as_ref().map(|tag| {
                git(root, &["show", &format!("{tag}:{relative}")])
                    .ok()
                    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            });
            let base_version = previous
                .as_ref()
                .and_then(|p| p.as_ref())
                .and_then(|p| p.get("version"))
                .and_then(Value::as_str);
            let baseline = match (&previous, base_version) {
                (None, _) => Baseline::Unknown,
                (Some(_), Some(version)) => Baseline::Version(version),
                (Some(_), None) => Baseline::Missing,
            };
            violations.extend(check(&relative, &manifest, baseline));
            violations.extend(check_accent(&relative, &manifest));
            let icon = format!("{base}/{slug}/icon.svg");
            if let Ok(svg) = std::fs::read_to_string(root.join(&icon)) {
                violations.extend(check_icon(&icon, &svg));
            }
            let slug_path = format!("{base}/{slug}");
            // 内置插件是原生代码、不经过 WASM 权限检查，只有在线插件需要声明
            if *base == "market" {
                violations.extend(permission_violations(root, &slug_path, &manifest));
            }
            let locales = locales(&root.join(&slug_path), &manifest);
            let plugin = Plugin {
                relative: &relative,
                manifest: &manifest,
                locales: &locales,
            };
            violations.extend(interfaces::check(
                &plugin,
                require_interfaces(&slug_path, &manifest, baseline),
            ));
        }
    }
    violations
}

#[cfg(test)]
#[path = "manifests_test.rs"]
mod tests;
