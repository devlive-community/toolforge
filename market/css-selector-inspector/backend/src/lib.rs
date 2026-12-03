//! CSS 选择器解析与特异性计算后端：把选择器拆成复合段与简单选择器，
//! 计算 (a,b,c) 特异性（:not/:is 取其参数中最高特异性），给出逐项解释
//! 与告警（通用选择器、tag+#id 过度限定、过深嵌套等）。
//! 真实 DOM 匹配不在后端职责内（v1 无引擎）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct CssSelectorInspector {
    manifest: Manifest,
}

impl Default for CssSelectorInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for CssSelectorInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "analyze" => to_value(analyze(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(CssSelectorInspector);

const MAX_LENGTH: usize = 1000;

#[derive(Debug, PartialEq, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SimpleKind {
    /// 标签或 *
    Type,
    Id,
    Class,
    /// [attr] / [attr=value]
    Attribute,
    /// :pseudo-class（含 :not/:is/:where 参数不计自身的规则）
    PseudoClass,
    /// ::pseudo-element
    PseudoElement,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleSelector {
    /// 原文
    pub text: String,
    /// simple.<kind>
    pub kind: SimpleKind,
    /// 特异性贡献：(a,b,c) 单项
    pub weight: [u8; 3],
    /// :not/:is/:where 的参数（原文）
    pub argument: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compound {
    /// 与前一个复合段之间的组合器：descendant / child / sibling / next-sibling / none
    pub combinator: &'static str,
    pub simples: Vec<SimpleSelector>,
    pub weight: [u8; 3],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// warning.<key>
    pub key: &'static str,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub selector: String,
    pub compounds: Vec<Compound>,
    pub specificity: [u8; 3],
    pub warnings: Vec<Warning>,
    /// 特异性等价说明：如 "等于一个 id 选择器"
    pub equals: &'static str,
}

/// 拆复合段：按顶层组合器（空格 / > / + / ~）切分；
/// 跟踪括号深度，:not(...) 等参数内部的空白与组合器不参与切分。
/// 返回 [(复合段文本, 自身前导组合器)]，首段组合器 none。
fn split_compounds(selector: &str) -> Vec<(String, &'static str)> {
    let mut parts: Vec<(String, &'static str)> = Vec::new();
    let mut current = String::new();
    let mut current_combinator: &'static str = "none";
    let mut pending_space = false;
    let mut depth = 0usize;
    for ch in selector.chars() {
        if depth == 0 {
            match ch {
                '(' => depth += 1,
                ')' => {}
                ' ' | '\t' | '\n' => {
                    if !current.is_empty() {
                        pending_space = true;
                    }
                    continue;
                }
                '>' | '+' | '~' => {
                    // 组合器属于下一段：先结算当前段
                    parts.push((std::mem::take(&mut current), current_combinator));
                    current_combinator = match ch {
                        '>' => "child",
                        '+' => "next-sibling",
                        _ => "sibling",
                    };
                    pending_space = false;
                    continue;
                }
                _ => {}
            }
            // 非组合器字符：若前面有待结算的空白，则是后代关系
            if pending_space && !current.is_empty() {
                parts.push((std::mem::take(&mut current), current_combinator));
                current_combinator = "descendant";
                pending_space = false;
            }
        } else if ch == ')' {
            depth -= 1;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        parts.push((current, current_combinator));
    }
    parts
}

/// 拆复合段内的简单选择器（容忍 :not(...) 内的括号）
fn split_simples(compound: &str) -> Vec<String> {
    let mut simples = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for ch in compound.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            // 新 simple 的起始符；'::' 的第二个冒号不切分（伪元素整体）
            '.' | '#' | '[' if depth == 0 && !current.is_empty() => {
                simples.push(std::mem::take(&mut current));
                current.push(ch);
            }
            ':' if depth == 0 && !current.is_empty() && !current.ends_with(':') => {
                simples.push(std::mem::take(&mut current));
                current.push(ch);
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        simples.push(current);
    }
    simples
}

/// 解析单个简单选择器
fn parse_simple(text: &str) -> PluginResult<SimpleSelector> {
    if text.is_empty() {
        return Err(PluginError::new("sel.empty_simple"));
    }
    let make = |kind: SimpleKind, weight: [u8; 3], argument: Option<String>| SimpleSelector {
        text: text.to_owned(),
        kind,
        weight,
        argument,
    };
    if let Some(rest) = text.strip_prefix("::") {
        return Ok(make(
            SimpleKind::PseudoElement,
            [0, 0, 1],
            Some(rest.to_owned()),
        ));
    }
    if let Some(rest) = text.strip_prefix(':') {
        let (name, argument) = match rest.find('(') {
            Some(position) => (
                &rest[..position],
                Some(rest[position + 1..rest.len() - 1].to_owned()),
            ),
            None => (rest, None),
        };
        // :not/:is 取参数中的最高特异性；:where 恒为零（CSS Selectors 4）
        let weight = match name {
            "not" | "is" => {
                let argument_text = argument.clone().unwrap_or_default();
                highest_specificity_in(&argument_text)?
            }
            "where" => [0, 0, 0],
            _ => [0, 1, 0],
        };
        return Ok(make(SimpleKind::PseudoClass, weight, argument));
    }
    if text.starts_with('.') {
        return Ok(make(SimpleKind::Class, [0, 1, 0], None));
    }
    if text.starts_with('#') {
        return Ok(make(SimpleKind::Id, [1, 0, 0], None));
    }
    if text.starts_with('[') {
        if !text.ends_with(']') {
            return Err(PluginError::new("sel.bad_attribute").with("text", text));
        }
        return Ok(make(SimpleKind::Attribute, [0, 1, 0], None));
    }
    if text == "*" {
        return Ok(make(SimpleKind::Type, [0, 0, 0], None));
    }
    if text
        .chars()
        .next()
        .map(|c| c.is_ascii_alphabetic() || c == '-')
        .unwrap_or(false)
    {
        return Ok(make(SimpleKind::Type, [0, 0, 1], None));
    }
    Err(PluginError::new("sel.bad_simple").with("text", text))
}

/// 计算参数列表中的最高特异性（:not/:is 语义）：先按顶层逗号拆成多个
/// 选择器，每个选择器取其复合段权重之和，再取整体最大值
fn highest_specificity_in(argument: &str) -> PluginResult<[u8; 3]> {
    let mut best = [0u8, 0, 0];
    let mut depth = 0usize;
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in argument.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => pieces.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    pieces.push(current);
    for piece in pieces {
        let mut weight = [0u8, 0, 0];
        for compound_text in split_compounds(piece.trim()) {
            for simple_text in split_simples(&compound_text.0) {
                let simple = parse_simple(&simple_text)?;
                for (slot, add) in weight.iter_mut().zip(simple.weight) {
                    *slot = slot.saturating_add(add);
                }
            }
        }
        if (weight[0], weight[1], weight[2]) > (best[0], best[1], best[2]) {
            best = weight;
        }
    }
    Ok(best)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 选择器文本
    pub selector: String,
}

pub fn analyze(args: Args) -> PluginResult<Output> {
    let selector = args.selector.trim();
    if selector.is_empty() {
        return Err(PluginError::new("sel.empty_selector"));
    }
    if selector.chars().count() > MAX_LENGTH {
        return Err(PluginError::new("sel.too_long").with("max", MAX_LENGTH));
    }
    let mut compounds = Vec::new();
    let mut total = [0u8, 0, 0];
    for (text, combinator) in split_compounds(selector) {
        let mut simples = Vec::new();
        let mut weight = [0u8, 0, 0];
        for simple_text in split_simples(&text) {
            let simple = parse_simple(&simple_text)?;
            for (slot, add) in weight.iter_mut().zip(simple.weight) {
                *slot = slot.saturating_add(add);
            }
            simples.push(simple);
        }
        for index in 0..3 {
            total[index] = total[index].saturating_add(weight[index]);
        }
        compounds.push(Compound {
            combinator,
            simples,
            weight,
        });
    }
    // 告警
    let mut warnings = Vec::new();
    let depth = compounds.len();
    if depth >= 4 {
        warnings.push(Warning {
            key: "deep_nesting",
            detail: depth.to_string(),
        });
    }
    for compound in &compounds {
        let has_id = compound.simples.iter().any(|s| s.kind == SimpleKind::Id);
        let has_type = compound
            .simples
            .iter()
            .any(|s| s.kind == SimpleKind::Type && s.text != "*");
        if has_id && has_type {
            warnings.push(Warning {
                key: "tag_with_id",
                detail: compound
                    .simples
                    .iter()
                    .map(|s| s.text.clone())
                    .collect::<Vec<_>>()
                    .join(""),
            });
        }
        if compound.simples.iter().any(|s| s.text == "*") {
            warnings.push(Warning {
                key: "universal_selector",
                detail: compound
                    .simples
                    .iter()
                    .map(|s| s.text.clone())
                    .collect::<Vec<_>>()
                    .join(""),
            });
        }
    }
    let equals = match (total[0], total[1], total[2]) {
        (1, 0, 0) => "one_id",
        (0, 1, 0) => "one_class",
        (0, 2, 0) => "two_classes",
        (0, 0, 1) => "one_type",
        (0, 0, 0) => "zero",
        _ => "other",
    };
    Ok(Output {
        selector: selector.to_owned(),
        compounds,
        specificity: total,
        warnings,
        equals,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
