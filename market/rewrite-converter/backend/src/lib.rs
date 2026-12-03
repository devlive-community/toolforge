//! Apache mod_rewrite ↔ Nginx rewrite 互转后端：常用规则子集的逐条转换，
//! 语义不完全等价处生成对照说明。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct RewriteConverter {
    manifest: Manifest,
}

impl Default for RewriteConverter {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for RewriteConverter {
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

tf_plugin_guest::export_plugin!(RewriteConverter);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// apache / nginx（源格式）
    pub source: String,
    /// 规则文本
    pub rules: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// 源规则原文
    pub source_line: String,
    /// 目标规则
    pub converted: String,
    /// 语义差异说明（i18n 键 + 参数）
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub target: String,
    pub rules: Vec<Rule>,
    /// 无法等价转换的行（原文 + 原因键）
    pub unsupported: Vec<String>,
}

/// 提取 Apache 行内的引号参数
fn apache_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Nginx location 行的引号参数
fn nginx_args(line: &str) -> Vec<String> {
    apache_args(line)
}

pub fn convert(args: Args) -> PluginResult<Output> {
    if args.rules.trim().is_empty() {
        return Err(PluginError::new("rewrite.empty_rules"));
    }
    if args.rules.len() > 256 * 1024 {
        return Err(PluginError::new("rewrite.too_large").with("max", 256 * 1024));
    }
    let source = args.source.to_lowercase();
    if !matches!(source.as_str(), "apache" | "nginx") {
        return Err(PluginError::new("rewrite.bad_source").with("source", args.source));
    }
    let mut rules = Vec::new();
    let mut unsupported = Vec::new();
    let mut nginx_rewrite_flags = false;
    for (index, raw_line) in args.rules.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line_number = index + 1;
        match source.as_str() {
            "apache" => {
                let upper = line.to_uppercase();
                if upper.starts_with("REWRITERULE") {
                    let parts = apache_args(line);
                    if parts.len() < 3 {
                        unsupported.push(format!("{line_number}: incomplete RewriteRule"));
                        continue;
                    }
                    let pattern = parts[1].clone();
                    let target = parts[2].clone();
                    let flags = parts.get(3).cloned().unwrap_or_default();
                    let last = flags.to_uppercase().contains('L');
                    let redirect = flags.to_uppercase().contains('R');
                    let mut nginx_line = if target.starts_with("http") {
                        format!("rewrite {} {} permanent;", pattern, target)
                    } else if redirect {
                        format!("rewrite ^{pattern}$ {target} permanent;")
                    } else if last {
                        format!("rewrite ^{pattern}$ {target} last;")
                    } else {
                        format!("rewrite ^{pattern}$ {target} break;")
                    };
                    if pattern.starts_with('^') && pattern.ends_with('$') {
                        nginx_line = format!(
                            "rewrite {pattern} {target} {};",
                            if redirect {
                                "permanent"
                            } else if last {
                                "last"
                            } else {
                                "break"
                            }
                        );
                    }
                    let mut notes = Vec::new();
                    if last {
                        notes.push("flag_l".to_owned());
                    }
                    if flags.to_uppercase().contains("QSA") {
                        notes.push("qsa".to_owned());
                        nginx_line = nginx_line.replace('?', "?$args");
                    }
                    rules.push(Rule {
                        source_line: line.to_owned(),
                        converted: nginx_line,
                        notes,
                    });
                } else if upper.starts_with("REWRITECOND") {
                    let parts = apache_args(line);
                    if parts.len() >= 2
                        && (parts[1].contains("%{REQUEST_FILENAME}")
                            || parts[1].contains("-f")
                            || parts[1].contains("-d"))
                    {
                        unsupported.push(format!(
                            "{line_number}: file-existence condition (use try_files)"
                        ));
                    } else {
                        unsupported.push(format!("{line_number}: RewriteCond"));
                    }
                    nginx_rewrite_flags = true;
                } else if upper.starts_with("REDIRECT") {
                    let parts = apache_args(line);
                    if parts.len() >= 3 {
                        rules.push(Rule {
                            source_line: line.to_owned(),
                            converted: format!("rewrite ^{}$ {} permanent;", parts[1], parts[2]),
                            notes: Vec::new(),
                        });
                    }
                } else {
                    unsupported.push(format!("{line_number}: {upper}"));
                }
            }
            "nginx" => {
                let lower = line.to_lowercase();
                if lower.starts_with("rewrite ") {
                    let parts = nginx_args(line);
                    if parts.len() < 2 {
                        unsupported.push(format!("{line_number}: incomplete rewrite"));
                        continue;
                    }
                    let pattern = parts[1].clone();
                    let target = parts[2].clone();
                    let flags = parts.get(3).cloned().unwrap_or_default();
                    let mut apache_target = target.clone();
                    let mut notes = Vec::new();
                    let mut redirect_flag = "";
                    if flags.contains("permanent") {
                        redirect_flag = "[R=301,L]";
                    } else if flags.contains("redirect") {
                        redirect_flag = "[R=302,L]";
                    }
                    if !redirect_flag.is_empty() {
                        apache_target = format!("{target} [R=301,L]");
                    } else {
                        notes.push("flag_last".to_owned());
                    }
                    if target.contains("$args") {
                        notes.push("qsa".to_owned());
                        apache_target = apache_target.replace("? $args", "?%{QUERY_STRING}");
                    }
                    rules.push(Rule {
                        source_line: line.to_owned(),
                        converted: format!("RewriteRule {pattern} {apache_target}"),
                        notes,
                    });
                    nginx_rewrite_flags = true;
                } else if lower.starts_with("try_files") {
                    unsupported.push(format!("{line_number}: try_files (use RewriteCond -f/-d)"));
                } else {
                    unsupported.push(format!("{line_number}: {line}"));
                }
            }
            _ => unreachable!(),
        }
    }
    let _ = nginx_rewrite_flags;
    let target_format = if source == "apache" {
        "nginx"
    } else {
        "apache"
    };
    Ok(Output {
        target: target_format.to_owned(),
        rules,
        unsupported,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
