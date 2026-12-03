//! JS/TS 压缩与美化后端：手写 tokenizer（字符串/模板串含 ${} 嵌套、
//! 注释、正则字面量的除法歧义消解），在其上做压缩（去注释与空白，保留
//! 歧义必要空格）与美化（括号深度缩进）。标识符 mangle 与死代码消除需要
//! 作用域分析，首版不含。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct JsMinifyBeautify {
    manifest: Manifest,
}

impl Default for JsMinifyBeautify {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for JsMinifyBeautify {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "process" => to_value(process(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(JsMinifyBeautify);

const MAX_SOURCE: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// 字符串/模板串（含引号，原文保留）
    Str,
    /// 正则字面量（原文保留）
    Regex,
    /// 行/块注释（kind: line/block）
    Comment(&'static str),
    /// 标识符/关键字
    Ident,
    /// 数字
    Number,
    /// 其他标点
    Punct,
}

#[derive(Debug, Clone)]
struct TokenData {
    text: String,
    kind: Token,
}

/// 前一个有效（非注释）token 是否使 `/` 成为正则起点：
/// 标识符/数字/字符串/正则之后是除法；仅特定关键字后允许正则
fn regex_allowed(prev: Option<&TokenData>) -> bool {
    match prev {
        None => true,
        Some(token) => match token.kind {
            Token::Str | Token::Regex | Token::Number => false,
            Token::Ident => matches!(
                token.text.as_str(),
                "return"
                    | "typeof"
                    | "case"
                    | "in"
                    | "of"
                    | "new"
                    | "delete"
                    | "void"
                    | "instanceof"
                    | "do"
                    | "else"
                    | "yield"
                    | "await"
            ),
            Token::Punct => matches!(
                token.text.as_str(),
                "(" | "["
                    | "{"
                    | ","
                    | ";"
                    | "="
                    | ":"
                    | "!"
                    | "&"
                    | "|"
                    | "?"
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "^"
                    | "<"
                    | ">"
                    | "=>"
                    | "=="
                    | "==="
                    | "!="
                    | "!=="
                    | "&&"
                    | "||"
                    | "??"
            ),
            Token::Comment(_) => true,
        },
    }
}

/// 词法切分
fn tokenize(source: &str) -> PluginResult<Vec<TokenData>> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\n' => {
                index += 1;
            }
            ' ' | '\t' | '\r' => index += 1,
            '/' if chars.get(index + 1) == Some(&'/') => {
                let start = index;
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                }
                tokens.push(TokenData {
                    text: chars[start..index].iter().collect(),
                    kind: Token::Comment("line"),
                });
            }
            '/' if chars.get(index + 1) == Some(&'*') => {
                let start = index;
                index += 2;
                while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                    index += 1;
                }
                index = (index + 2).min(chars.len());
                tokens.push(TokenData {
                    text: chars[start..index].iter().collect(),
                    kind: Token::Comment("block"),
                });
            }
            '"' | '\'' => {
                let quote = ch;
                let start = index;
                index += 1;
                while index < chars.len() {
                    if chars[index] == '\\' {
                        index += 2;
                        continue;
                    }
                    if chars[index] == quote || chars[index] == '\n' {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
                tokens.push(TokenData {
                    text: chars[start..index.min(chars.len())].iter().collect(),
                    kind: Token::Str,
                });
            }
            '`' => {
                // 模板串：处理 ${} 嵌套（一层代码模式，内含字符串/嵌套模板）
                let start = index;
                index += 1;
                let mut brace_depth = 0usize;
                while index < chars.len() {
                    let current = chars[index];
                    if current == '\\' {
                        index += 2;
                        continue;
                    }
                    if brace_depth == 0 {
                        if current == '`' {
                            index += 1;
                            break;
                        }
                        if current == '$' && chars.get(index + 1) == Some(&'{') {
                            brace_depth = 1;
                            index += 2;
                            continue;
                        }

                        index += 1;
                    } else {
                        match current {
                            '{' => brace_depth += 1,
                            '}' => {
                                brace_depth -= 1;
                                if brace_depth == 0 {
                                    index += 1;
                                    continue;
                                }
                            }
                            '"' | '\'' => {
                                let quote = current;
                                index += 1;
                                while index < chars.len() {
                                    if chars[index] == '\\' {
                                        index += 2;
                                        continue;
                                    }
                                    if chars[index] == quote {
                                        index += 1;
                                        break;
                                    }
                                    index += 1;
                                }
                                continue;
                            }
                            '`' => {
                                // 嵌套模板：粗略跳到配对反引号
                                index += 1;
                                while index < chars.len() && chars[index] != '`' {
                                    if chars[index] == '\\' {
                                        index += 1;
                                    }
                                    index += 1;
                                }
                                index += 1;
                                continue;
                            }
                            '\n' => {}
                            _ => {}
                        }
                        index += 1;
                    }
                }
                tokens.push(TokenData {
                    text: chars[start..index.min(chars.len())].iter().collect(),
                    kind: Token::Str,
                });
            }
            '/' => {
                // 正则 vs 除法：看前一个有效 token
                let prev = tokens
                    .iter()
                    .rev()
                    .find(|t| !matches!(t.kind, Token::Comment(_)))
                    .cloned();
                if regex_allowed(prev.as_ref()) {
                    let start = index;
                    index += 1;
                    let mut in_class = false;
                    while index < chars.len() {
                        match chars[index] {
                            '\\' => index += 1,
                            '[' => in_class = true,
                            ']' => in_class = false,
                            '/' if !in_class => {
                                index += 1;
                                break;
                            }
                            '\n' => break,
                            _ => {}
                        }
                        index += 1;
                    }
                    // 标志位
                    while index < chars.len() && chars[index].is_ascii_alphabetic() {
                        index += 1;
                    }
                    tokens.push(TokenData {
                        text: chars[start..index.min(chars.len())].iter().collect(),
                        kind: Token::Regex,
                    });
                } else {
                    let start = index;
                    index += 1;
                    tokens.push(TokenData {
                        text: chars[start..index].iter().collect(),
                        kind: Token::Punct,
                    });
                }
            }
            c if c.is_ascii_digit() => {
                let start = index;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric()
                        || chars[index] == '.'
                        || chars[index] == '_')
                {
                    index += 1;
                }
                tokens.push(TokenData {
                    text: chars[start..index].iter().collect(),
                    kind: Token::Number,
                });
            }
            c if c.is_alphabetic() || c == '_' || c == '$' => {
                let start = index;
                while index < chars.len()
                    && (chars[index].is_alphanumeric()
                        || chars[index] == '_'
                        || chars[index] == '$')
                {
                    index += 1;
                }
                tokens.push(TokenData {
                    text: chars[start..index].iter().collect(),
                    kind: Token::Ident,
                });
            }
            // 多字符运算符
            _ => {
                let start = index;
                let two: String = chars[index..(index + 2).min(chars.len())].iter().collect();
                if matches!(
                    two.as_str(),
                    "=>" | "=="
                        | "!="
                        | "<="
                        | ">="
                        | "&&"
                        | "||"
                        | "??"
                        | "++"
                        | "--"
                        | "+="
                        | "-="
                        | "*="
                        | "/="
                        | "%="
                        | "**"
                        | "<<"
                        | ">>"
                        | "?."
                        | "??="
                ) {
                    index += 2;
                } else {
                    index += 1;
                }
                tokens.push(TokenData {
                    text: chars[start..index].iter().collect(),
                    kind: Token::Punct,
                });
            }
        }
    }
    Ok(tokens)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// JS/TS 源码
    pub source: String,
    /// minify / beautify
    pub mode: String,
    /// 美化缩进空格数（默认 2，1-8）
    #[serde(default)]
    pub indent: Option<u32>,
    /// 美化时是否移除注释（默认 false）
    #[serde(default)]
    pub remove_comments: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub mode: String,
    pub output: String,
    pub original_size: usize,
    pub new_size: usize,
    /// 压缩率百分比（minify 时 <100，beautify 时可能 >100）
    pub ratio: f64,
}

pub fn process(args: Args) -> PluginResult<Output> {
    let source = args.source;
    if source.trim().is_empty() {
        return Err(PluginError::new("js.empty_source"));
    }
    if source.len() > MAX_SOURCE {
        return Err(PluginError::new("js.too_large").with("max", MAX_SOURCE));
    }
    let tokens = tokenize(&source)?;
    let output = match args.mode.as_str() {
        "minify" => minify(&tokens),
        "beautify" => {
            let indent = args.indent.unwrap_or(2).clamp(1, 8) as usize;
            let remove_comments = args.remove_comments.unwrap_or(false);
            beautify(&tokens, indent, remove_comments)
        }
        other => return Err(PluginError::new("js.bad_mode").with("mode", other)),
    };
    let original_size = source.len();
    let new_size = output.len();
    Ok(Output {
        mode: args.mode,
        output,
        original_size,
        new_size,
        ratio: if original_size > 0 {
            (new_size as f64 / original_size as f64) * 100.0
        } else {
            0.0
        },
    })
}

/// 相邻 token 之间是否必须保留空格（避免词法粘连或 ++/+- 歧义）
fn needs_space(prev: &TokenData, next: &TokenData) -> bool {
    use Token::*;
    let wordlike = |t: &TokenData| matches!(t.kind, Ident | Number);
    if wordlike(prev) && wordlike(next) {
        return true;
    }
    // 保留字粘连（return x）
    if matches!(prev.kind, Ident) && wordlike(next) {
        return true;
    }
    if wordlike(prev) && matches!(next.kind, Punct) && matches!(next.text.as_str(), "(") {
        return false;
    }
    // + + / - - / + - / - + 组合
    if (prev.text == "+" && matches!(next.text.as_str(), "+" | "-"))
        || (prev.text == "-" && matches!(next.text.as_str(), "+" | "-"))
    {
        return true;
    }
    // 注释行尾不能与后续拼接
    if matches!(prev.kind, Token::Comment("line")) {
        return true;
    }
    false
}

fn minify(tokens: &[TokenData]) -> String {
    let mut out = String::with_capacity(tokens.iter().map(|t| t.text.len()).sum());
    let mut last: Option<&TokenData> = None;
    for token in tokens {
        if matches!(token.kind, Token::Comment(_)) {
            continue;
        }
        if let Some(prev) = last
            && needs_space(prev, token)
        {
            out.push(' ');
        }
        out.push_str(&token.text);
        last = Some(token);
    }
    out
}

fn beautify(tokens: &[TokenData], indent_width: usize, remove_comments: bool) -> String {
    let indent = " ".repeat(indent_width);
    let mut out = String::new();
    let mut depth = 0usize;
    let mut newline = true;
    let newline_at = |out: &str| out.ends_with('\n') || out.is_empty();
    let push_line = |out: &mut String, depth: usize, text: &str, indent: &str| {
        out.push_str(&indent.repeat(depth));
        out.push_str(text);
    };
    let mut last: Option<&TokenData> = None;
    let mut index = 0usize;
    while index < tokens.len() {
        let token = &tokens[index];
        index += 1;
        if matches!(token.kind, Token::Comment(_)) {
            if !remove_comments {
                // 保留注释（原样内联）
                if !newline_at(&out) {
                    out.push(' ');
                }
                out.push_str(token.text.trim());
            }
            continue;
        }
        let starts_block = token.text == "{";
        let ends_block = token.text == "}";
        let is_semicolon = token.text == ";";
        if ends_block {
            depth = depth.saturating_sub(1);
            if !newline_at(&out) {
                out.push('\n');
            }
            push_line(&mut out, depth, "}", &indent);
            newline = true;
            last = Some(token);
            continue;
        }
        if newline {
            if !newline_at(&out) {
                out.push('\n');
            }
            push_line(&mut out, depth, &token.text, &indent);
            newline = false;
        } else {
            if let Some(prev) = last
                && (needs_space(prev, token)
                    || (matches!(prev.kind, Token::Comment(_)) && !remove_comments))
            {
                out.push(' ');
            }
            out.push_str(&token.text);
        }
        if starts_block {
            depth += 1;
            out.push('\n');
            newline = true;
        } else if is_semicolon {
            // for(;;) 内的分号不换行：粗略判断——分号后紧跟 ")" 则不换
            let next_significant = tokens[index..]
                .iter()
                .find(|t| !matches!(t.kind, Token::Comment(_)))
                .map(|t| t.text.as_str());
            if next_significant != Some(")") {
                out.push('\n');
                newline = true;
            }
        }
        last = Some(token);
    }
    out
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
