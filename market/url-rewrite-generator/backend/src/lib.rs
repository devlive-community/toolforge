//! 伪静态规则生成后端：把动态 URL ↔ 静态 URL 的映射模式编译为
//! Nginx / Apache .htaccess / IIS web.config 三种重写规则。
//! 模式语法：{name} 任意段、{name:d} 数字段、{?name} 可选段；
//! 捕获组按静态形式中的出现顺序编号。批量 301 假定查询串按书写顺序。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct UrlRewriteGenerator {
    manifest: Manifest,
}

impl Default for UrlRewriteGenerator {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for UrlRewriteGenerator {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "generate" => to_value(generate(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(UrlRewriteGenerator);

const MAX_RULES: usize = 100;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 映射规则，每条 "动态URL|静态URL"，如 "/product.php?id={id:d}|/product/{id}"
    pub rules: Vec<String>,
    /// 规则名前缀（默认 rule）
    #[serde(default)]
    pub name_prefix: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleOutput {
    pub index: usize,
    /// 动态 URL 模式
    pub source: String,
    /// 静态 URL 模式
    pub target: String,
    /// 静态形式的正则（含捕获组）
    pub static_regex: String,
    /// nginx 规则行
    pub nginx: String,
    /// apache 规则行
    pub apache: String,
    /// iis 规则行（XML 片段）
    pub iis: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub rules: Vec<RuleOutput>,
    /// 合并好的完整配置（三种）
    pub nginx_conf: String,
    pub apache_conf: String,
    pub iis_conf: String,
}

/// 模式段类型
#[derive(Debug, PartialEq)]
enum Segment {
    /// 固定文本
    Literal(String),
    /// {name} 或 {name:d}
    Capture { name: String, digits: bool },
    /// {?name} 可选段
    Optional { name: String },
}

/// 解析 URL 模式为段序列
fn parse_pattern(pattern: &str) -> PluginResult<Vec<Segment>> {
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' {
            if !literal.is_empty() {
                segments.push(Segment::Literal(std::mem::take(&mut literal)));
            }
            let mut token = String::new();
            let optional = if chars.peek() == Some(&'?') {
                chars.next();
                true
            } else {
                false
            };
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
                token.push(inner);
            }
            if token.is_empty() {
                return Err(PluginError::new("rewrite.empty_placeholder").with("pattern", pattern));
            }
            if optional {
                segments.push(Segment::Optional { name: token });
            } else if let Some(name) = token.strip_suffix(":d") {
                segments.push(Segment::Capture {
                    name: name.to_owned(),
                    digits: true,
                });
            } else {
                segments.push(Segment::Capture {
                    name: token,
                    digits: false,
                });
            }
        } else {
            literal.push(ch);
        }
    }
    if !literal.is_empty() {
        segments.push(Segment::Literal(literal));
    }
    if segments.is_empty() {
        return Err(PluginError::new("rewrite.empty_pattern"));
    }
    Ok(segments)
}

fn escape_regex(text: &str) -> String {
    text.chars()
        .flat_map(|c| match c {
            '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '^' | '$' | '|' | '\\' => {
                vec!['\\', c]
            }
            _ => vec![c],
        })
        .collect()
}

/// 静态 URL 模式 → 正则 + 名字→组号映射；digits_names 为动态侧
/// 声明为 {name:d} 的参数名，静态捕获沿用其数字约束
fn compile_static(
    pattern: &str,
    digits_names: &[String],
) -> PluginResult<(String, Vec<(String, bool)>)> {
    let segments = parse_pattern(pattern)?;
    let mut regex = String::from("^");
    let mut captures = Vec::new();
    for segment in &segments {
        match segment {
            Segment::Literal(text) => regex.push_str(&escape_regex(text)),
            Segment::Capture { name, digits } => {
                let digits = *digits || digits_names.iter().any(|n| n == name);
                captures.push((name.clone(), digits));
                regex.push_str(if digits { "([0-9]+)" } else { "([^/]+)" });
            }
            Segment::Optional { name } => {
                let digits = digits_names.iter().any(|n| n == name);
                captures.push((name.clone(), digits));
                regex.push_str(if digits {
                    "(?:/([0-9]+))?"
                } else {
                    "(?:/([^/]+))?"
                });
            }
        }
    }
    regex.push('$');
    Ok((regex, captures))
}

/// 动态 URL 模式：拆出 path 与查询参数名列表
fn split_dynamic(pattern: &str) -> (String, Vec<String>) {
    match pattern.split_once('?') {
        Some((path, query)) => {
            let names = query
                .split('&')
                .filter_map(|pair| pair.split('=').next())
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            (path.to_owned(), names)
        }
        None => (pattern.to_owned(), Vec::new()),
    }
}

/// 动态侧的替换串：nginx 用 $n，apache 规则体用 $n，查询串引用在 RewriteCond 用 %n
fn backref(index: usize) -> String {
    format!("${index}")
}

fn generate_rule(index: usize, text: &str, name_prefix: &str) -> PluginResult<RuleOutput> {
    let (source, target) = text
        .split_once('|')
        .ok_or_else(|| PluginError::new("rewrite.bad_rule").with("index", index as u64))?;
    let source = source.trim();
    let target = target.trim();
    if source.is_empty() || target.is_empty() {
        return Err(PluginError::new("rewrite.bad_rule").with("index", index as u64));
    }
    // 收集动态侧声明为 {name:d} 的参数名
    let digits_names: Vec<String> = parse_pattern(source)
        .map(|segments| {
            segments
                .into_iter()
                .filter_map(|segment| match segment {
                    Segment::Capture { name, digits: true } => Some(name),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let (static_regex, captures) = compile_static(target, &digits_names)?;
    let (dyn_path, dyn_params) = split_dynamic(source);
    // 动态侧替换：按参数名查组号
    let group_of = |name: &str| -> Option<usize> {
        captures
            .iter()
            .position(|(capture_name, _)| capture_name == name)
            .map(|position| position + 1)
    };
    // 静态→动态（内部重写）：目标 = 动态 path 字面量 + 查询参数 name=$n
    let mut params: Vec<String> = Vec::new();
    for param in &dyn_params {
        match group_of(param) {
            Some(group) => params.push(format!("{param}={}", backref(group))),
            None => {
                return Err(PluginError::new("rewrite.unknown_param")
                    .with("param", param.clone())
                    .with("index", index as u64));
            }
        }
    }
    let dynamic_target = if params.is_empty() {
        dyn_path.clone()
    } else {
        format!("{dyn_path}?{}", params.join("&"))
    };
    // 301 方向：动态 → 静态。查询串整串匹配（按书写顺序）
    let query_regex = if dyn_params.is_empty() {
        String::new()
    } else {
        let mut query_regex = String::from("^");
        let mut parts: Vec<String> = Vec::new();
        // 动态模式里的参数值占位 {name:d} → ([0-9]+)，{name} → ([^&]+)
        let query_part = source.split_once('?').map(|(_, query)| query).unwrap_or("");
        let mut expected = 0usize;
        for (position, pair) in query_part.split('&').enumerate() {
            let Some((name, value_pattern)) = pair.split_once('=') else {
                continue;
            };
            if position > 0 || !parts.is_empty() {
                parts.push("&".to_owned());
            }
            if value_pattern.trim() == format!("{{{name}:d}}") {
                parts.push(format!("{name}=([0-9]+)"));
                expected += 1;
            } else if value_pattern.trim() == format!("{{{name}}}") {
                parts.push(format!("{name}=([^&]+)"));
                expected += 1;
            } else {
                parts.push(format!("{name}={}", escape_regex(value_pattern)));
            }
        }
        let _ = expected;
        query_regex.push_str(&parts.join(""));
        query_regex.push('$');
        query_regex
    };
    // 301 的静态目标：动态 path 的占位符按查询参数顺序回填 %1..%n（apache）
    // nginx 用捕获组 $1..$n（args 匹配）
    let mut static_target = target.to_owned();
    let mut group = 1usize;
    for name in &dyn_params {
        for token in [
            format!("{{{name}}}"),
            format!("{{{name}:d}}"),
            format!("{{?{name}}}"),
        ] {
            if let Some(position) = static_target.find(&token) {
                static_target.replace_range(position..position + token.len(), &format!("${group}"));
                group += 1;
                break;
            }
        }
    }
    let rule_name = format!("{name_prefix}-{}", index + 1);
    // nginx
    let mut nginx = format!("rewrite {static_regex} {dynamic_target} last;");
    if !query_regex.is_empty() {
        nginx.push_str(&format!(
            "\nif ($args ~ \"{query_regex}\") {{ return 301 {static_target}; }}"
        ));
    }
    // apache
    let mut apache = format!("RewriteRule {static_regex} {dynamic_target} [L]");
    if !query_regex.is_empty() {
        // .htaccess 的 RewriteRule 不含前导斜杠，加锚定
        let path_regex = format!("^{}$", escape_regex(dyn_path.trim_start_matches('/')));
        apache.push_str(&format!(
            "\nRewriteCond %{{QUERY_STRING}} {query_regex}\nRewriteRule {path_regex} {} [R=301,L]",
            static_target.replace('$', "%")
        ));
    }
    // iis
    let mut iis = format!(
        r#"<rule name="{rule_name}-rewrite" stopProcessing="true"><match url="{static_regex}" /><action type="Rewrite" url="{dynamic_target}" /></rule>"#
    );
    if !query_regex.is_empty() {
        iis.push_str(&format!(
            r#"<rule name="{rule_name}-redirect" stopProcessing="true"><match url="{}" /><conditions><add input="{{QUERY_STRING}}" pattern="{query_regex}" /></conditions><action type="Redirect" url="{static_target}" redirectType="Permanent" /></rule>"#,
            escape_regex(dyn_path.trim_start_matches('/'))
        ));
    }
    Ok(RuleOutput {
        index,
        source: source.to_owned(),
        target: target.to_owned(),
        static_regex,
        nginx,
        apache,
        iis,
    })
}

pub fn generate(args: Args) -> PluginResult<Output> {
    if args.rules.is_empty() {
        return Err(PluginError::new("rewrite.empty_rules"));
    }
    if args.rules.len() > MAX_RULES {
        return Err(PluginError::new("rewrite.too_many").with("max", MAX_RULES));
    }
    let name_prefix = args.name_prefix.as_deref().unwrap_or("rule").trim();
    let mut rules = Vec::new();
    for (index, text) in args.rules.iter().enumerate() {
        if text.trim().is_empty() {
            continue;
        }
        rules.push(generate_rule(index, text, name_prefix)?);
    }
    if rules.is_empty() {
        return Err(PluginError::new("rewrite.empty_rules"));
    }
    let nginx_conf = format!(
        "# nginx\n{}\n",
        rules
            .iter()
            .map(|rule| rule.nginx.clone())
            .collect::<Vec<_>>()
            .join("\n")
    );
    let apache_conf = format!(
        "# .htaccess\nRewriteEngine On\n{}\n",
        rules
            .iter()
            .map(|rule| rule.apache.clone())
            .collect::<Vec<_>>()
            .join("\n")
    );
    let iis_conf = format!(
        "<rewrite>\n{}\n</rewrite>",
        rules
            .iter()
            .map(|rule| rule.iis.clone())
            .collect::<Vec<_>>()
            .join("\n")
    );
    Ok(Output {
        rules,
        nginx_conf,
        apache_conf,
        iis_conf,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
