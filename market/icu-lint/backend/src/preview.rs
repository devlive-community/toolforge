//! ICU 消息分支试算：给定样例参数值，按 select / plural / selectordinal
//! 规则递归选择分支并渲染文本。复数类别使用简化的英文规则（one = 整数
//! 1，其余 other），精确匹配 =N 优先；# 占位符替换为数值。日期/时间/数字
//! 样式参数按原样输出，复杂 CLDR 规则为数据扩充项。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tf_plugin_api::PluginResult;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// ICU 消息
    pub message: String,
    /// 样例参数："name=value"（value 为数字时按数值参与 plural 匹配）
    #[serde(default)]
    pub sample: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub output: String,
    /// 走过的分支（如 gender=female）
    pub used: Vec<String>,
    /// 消息中出现但样例未提供的参数
    pub missing: Vec<String>,
}

/// 参数值：数字或文本
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Number(f64),
    Text(String),
}

fn parse_sample(entries: &[String]) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    for entry in entries {
        if let Some((name, value)) = entry.split_once('=') {
            let name = name.trim().to_owned();
            let value = value.trim().to_owned();
            let parsed = if let Ok(number) = value.parse::<f64>() {
                Value::Number(number)
            } else {
                Value::Text(value)
            };
            map.insert(name, parsed);
        }
    }
    map
}

/// 找配对花括号（返回 index 指向 '}'）
fn find_matching(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_quote = false;
    for (index, ch) in chars.iter().enumerate().skip(open) {
        match ch {
            '\'' => in_quote = !in_quote,
            '{' if !in_quote => depth += 1,
            '}' if !in_quote => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// 解析分支体：name{content} 序列
fn parse_branches(body: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = body.chars().collect();
    let mut branches = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '{' {
            let before: String = chars[..index].iter().collect();
            let name = before.split_whitespace().last().unwrap_or("").to_owned();
            if let Some(close) = find_matching(&chars, index) {
                let content: String = chars[index + 1..close].iter().collect();
                branches.push((name, content));
                index = close + 1;
            } else {
                break;
            }
        } else {
            index += 1;
        }
    }
    branches
}

pub fn preview(args: Args) -> PluginResult<Output> {
    let message = args.message.trim().to_owned();
    if message.is_empty() {
        return Err(tf_plugin_api::PluginError::new("icu.empty_message"));
    }
    if message.len() > 1024 * 1024 {
        return Err(tf_plugin_api::PluginError::new("icu.too_large").with("max", 1024 * 1024));
    }
    let sample = parse_sample(&args.sample);
    let mut used = Vec::new();
    let mut missing = Vec::new();
    let chars: Vec<char> = message.chars().collect();
    let output = render(&chars, &sample, &mut used, &mut missing);
    Ok(Output {
        output,
        used,
        missing,
    })
}

fn render(
    chars: &[char],
    sample: &BTreeMap<String, Value>,
    used: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> String {
    let mut out = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\'' => {
                // '' → 字面 '；'x → 字面 x（转义下一个字符）
                if index + 1 < chars.len() && chars[index + 1] == '\'' {
                    out.push('\'');
                    index += 2;
                    continue;
                }
                if index + 1 < chars.len() {
                    out.push(chars[index + 1]);
                    index += 2;
                    continue;
                }
                index += 1;
            }
            '{' => {
                let Some(close) = find_matching(chars, index) else {
                    // 括号不平衡：原样输出剩余（lint 已单独报错）
                    out.extend(chars[index..].iter());
                    break;
                };
                let inner: String = chars[index + 1..close].iter().collect();
                out.push_str(&render_argument(&inner, sample, used, missing));
                index = close + 1;
            }
            '#' => {
                // plural 内的 # 占位：由 render_argument 上下文处理不到时按原样
                out.push('#');
                index += 1;
            }
            _ => {
                out.push(ch);
                index += 1;
            }
        }
    }
    out
}

fn render_argument(
    inner: &str,
    sample: &BTreeMap<String, Value>,
    used: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> String {
    let parts: Vec<&str> = inner.splitn(3, ',').collect();
    let name = parts[0].trim().to_owned();
    if parts.len() == 1 {
        // 简单替换
        return match sample.get(&name) {
            Some(Value::Number(n)) => format_number(*n),
            Some(Value::Text(text)) => text.clone(),
            None => {
                if !missing.contains(&name) {
                    missing.push(name.clone());
                }
                format!("{{{name}}}")
            }
        };
    }
    let kind = parts[1].trim();
    let body = parts.get(2).copied().unwrap_or("");
    let branches = parse_branches(body);
    let value = sample.get(&name);
    match kind {
        "select" => match value {
            Some(Value::Text(text)) => {
                let branch = branches.iter().find(|(key, _)| key == text);
                match branch {
                    Some((key, content)) => {
                        used.push(format!("{name}={key}"));
                        let inner_chars: Vec<char> = content.chars().collect();
                        render(&inner_chars, sample, used, missing)
                    }
                    None => {
                        // 落到 other 或原样输出占位
                        match branches.iter().find(|(key, _)| key == "other") {
                            Some((key, content)) => {
                                used.push(format!("{name}=other(fallback)"));
                                let inner_chars: Vec<char> = content.chars().collect();
                                render(&inner_chars, sample, used, missing)
                            }
                            None => {
                                if !missing.contains(&name) {
                                    missing.push(name);
                                }
                                format!("{{{inner}}}")
                            }
                        }
                    }
                }
            }
            _ => {
                if !missing.contains(&name) {
                    missing.push(name.clone());
                }
                format!("{{{inner}}}")
            }
        },
        "plural" | "selectordinal" => {
            let Some(Value::Number(number)) = value else {
                if !missing.contains(&name) {
                    missing.push(name.clone());
                }
                return format!("{{{inner}}}");
            };
            let exact = format!("={}", format_number(*number));
            let branch = branches
                .iter()
                .find(|(key, _)| *key == exact)
                .or_else(|| {
                    // 简化英文规则：one = 整数 1
                    if *number == 1.0 && number.fract() == 0.0 {
                        branches.iter().find(|(key, _)| key == "one")
                    } else {
                        None
                    }
                })
                .or_else(|| branches.iter().find(|(key, _)| key == "other"));
            match branch {
                Some((key, content)) => {
                    used.push(format!("{name}={key}"));
                    let content = content.replace('#', &format_number(*number));
                    let inner_chars: Vec<char> = content.chars().collect();
                    render(&inner_chars, sample, used, missing)
                }
                None => format!("{{{inner}}}"),
            }
        }
        "number" | "date" | "time" => match value {
            Some(Value::Number(n)) => format_number(*n),
            Some(Value::Text(text)) => text.clone(),
            None => {
                if !missing.contains(&name) {
                    missing.push(name.clone());
                }
                format!("{{{inner}}}")
            }
        },
        _ => {
            // 未知类型：原样保留
            if !missing.contains(&name) && !sample.contains_key(&name) {
                missing.push(name.clone());
            }
            format!("{{{inner}}}")
        }
    }
}

fn format_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

#[cfg(test)]
#[path = "preview_test.rs"]
mod tests;
