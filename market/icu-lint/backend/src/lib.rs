//! ICU MessageFormat 语法检查后端（裁剪版）：括号平衡、参数提取（含嵌套）、
//! select/plural 分支校验（重复分支、缺 other）、引号转义提示。
//! 首版不支持 number/date skeleton、自定义 formatter、rich-text 与 MF2。

mod preview;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct IcuLint {
    manifest: Manifest,
}

impl Default for IcuLint {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for IcuLint {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "check" => to_value(check(parse_args(args)?)?),
            "preview" => to_value(preview::preview(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(IcuLint);

const MAX_MESSAGE: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// ICU 消息
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// issues.<key>
    pub rule: &'static str,
    /// 字符位置（0 起）
    pub position: usize,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub valid: bool,
    pub issues: Vec<Issue>,
    /// 提取到的参数名（含嵌套分支内）
    pub args: Vec<String>,
    /// 顶层与嵌套分支类型（argument / select / plural）
    pub branches: Vec<String>,
    pub unsupported_features: Vec<String>,
}

/// 递归下降简易解析：返回 (参数名集合, 分支类型列表)
fn parse_message(
    message: &str,
    issues: &mut Vec<Issue>,
    args: &mut Vec<String>,
    branches: &mut Vec<String>,
    unsupported: &mut Vec<String>,
) {
    let bytes: Vec<char> = message.chars().collect();
    let mut index = 0usize;
    let mut depth = 0usize;
    let mut in_quote = false;
    while index < bytes.len() {
        let ch = bytes[index];
        match ch {
            '\'' => {
                // ICU 转义：'' → 字面 '；'x → 字面 x
                if in_quote && index + 1 < bytes.len() && bytes[index + 1] == '\'' {
                    index += 2;
                    continue;
                }
                in_quote = !in_quote;
                index += 1;
            }
            '{' => {
                depth += 1;
                let close = find_matching(&bytes, index);
                let Some(close) = close else {
                    issues.push(Issue {
                        rule: "unbalanced_brace",
                        position: index,
                        detail: "}".into(),
                    });
                    return;
                };
                let inner: String = bytes[index + 1..close].iter().collect();
                // 参数名 = 第一个逗号前的部分
                let arg_name = inner.split(',').next().unwrap_or("").trim().to_owned();
                if !arg_name.is_empty() && !args.contains(&arg_name) {
                    args.push(arg_name);
                }
                let parts: Vec<&str> = inner.splitn(3, ',').collect();
                if parts.len() >= 2 {
                    let kind = parts[1].trim().to_owned();
                    branches.push(kind.clone());
                    match kind.as_str() {
                        "select" => {
                            check_select_branches(&inner, issues);
                        }
                        "plural" | "selectordinal" => {
                            check_plural_branches(&inner, issues);
                            branches.push("plural_branches".into());
                            // 递归解析嵌套分支体
                            if let Some(body_start) = inner.find('{') {
                                parse_message(
                                    &inner[body_start..],
                                    issues,
                                    args,
                                    branches,
                                    unsupported,
                                );
                            }
                        }
                        "number" | "date" | "time" => {
                            let feature = format!("argument_style:{}", kind);
                            if !unsupported.contains(&feature) {
                                unsupported.push(feature);
                            }
                        }
                        _ => {}
                    }
                }
                index = close + 1;
                depth -= 1;
            }
            '#' if depth > 0 => {
                // plural 内的 # 数字占位——首版不定位
                index += 1;
            }
            _ => index += 1,
        }
    }
    if in_quote {
        issues.push(Issue {
            rule: "unclosed_quote",
            position: index,
            detail: "'".into(),
        });
    }
    if depth > 0 {
        issues.push(Issue {
            rule: "unbalanced_brace",
            position: index,
            detail: "{".into(),
        });
    }
}

fn find_matching(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, &ch) in chars[open..].iter().enumerate() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn check_select_branches(inner: &str, issues: &mut Vec<Issue>) {
    // select 语法：{arg, select, other{...} male{...}}
    let body = inner.splitn(3, ',').nth(2).unwrap_or("");
    let mut seen: Vec<String> = Vec::new();
    let mut has_other = false;
    let chars: Vec<char> = body.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '{' {
            // 分支名是前一个空白段
            let before: String = chars[..index].iter().collect();
            let name = before.split_whitespace().last().unwrap_or("").to_owned();
            let close = find_matching(&chars, index);
            let Some(close) = close else {
                issues.push(Issue {
                    rule: "unbalanced_brace",
                    position: index + body.len() - chars.len(),
                    detail: "}".into(),
                });
                return;
            };
            if seen.contains(&name) {
                issues.push(Issue {
                    rule: "duplicate_branch",
                    position: index,
                    detail: name.clone(),
                });
            } else {
                seen.push(name.clone());
                if name == "other" {
                    has_other = true;
                }
            }
            index = close + 1;
        } else {
            index += 1;
        }
    }
    if !has_other {
        issues.push(Issue {
            rule: "missing_other",
            position: 0,
            detail: "select".into(),
        });
    }
}

fn check_plural_branches(inner: &str, issues: &mut Vec<Issue>) {
    let body = inner.splitn(3, ',').nth(2).unwrap_or("");
    let mut seen: Vec<String> = Vec::new();
    let mut has_other = false;
    let chars: Vec<char> = body.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '{' || chars[index] == '=' {
            // 分支名：=n 或类别名
            let before: String = chars[..index].iter().collect();
            let name = before
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches('=')
                .to_owned();
            let close = find_matching(&chars, index);
            let Some(close) = close else {
                issues.push(Issue {
                    rule: "unbalanced_brace",
                    position: index,
                    detail: "}".into(),
                });
                return;
            };
            if !name.is_empty() && seen.contains(&name) {
                issues.push(Issue {
                    rule: "duplicate_branch",
                    position: index,
                    detail: name.clone(),
                });
            } else if !name.is_empty() {
                seen.push(name.clone());
                if name == "other" {
                    has_other = true;
                }
            }
            index = close + 1;
        } else {
            index += 1;
        }
    }
    if !has_other {
        issues.push(Issue {
            rule: "missing_other",
            position: 0,
            detail: "plural".into(),
        });
    }
}

pub fn check(args: Args) -> PluginResult<Output> {
    if args.message.trim().is_empty() {
        return Err(PluginError::new("icu.empty_message"));
    }
    if args.message.len() > MAX_MESSAGE {
        return Err(PluginError::new("icu.too_large").with("max", MAX_MESSAGE));
    }
    let mut issues = Vec::new();
    let mut args_found = Vec::new();
    let mut branches = Vec::new();
    let mut unsupported = Vec::new();
    parse_message(
        &args.message,
        &mut issues,
        &mut args_found,
        &mut branches,
        &mut unsupported,
    );
    issues.sort_by_key(|issue| issue.position);
    let valid = issues.is_empty();
    Ok(Output {
        valid,
        issues,
        args: args_found,
        branches,
        unsupported_features: unsupported,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
