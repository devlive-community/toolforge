//! SEO 页面体检后端：对粘贴的 HTML 做基础检查（title/description/标题层级/
//! 图片 alt/OG/canonical/viewport/lang/链接统计），输出分级结果与修复建议。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct SeoAuditor {
    manifest: Manifest,
}

impl Default for SeoAuditor {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for SeoAuditor {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "audit" => to_value(audit(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(SeoAuditor);

const MAX_HTML: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    pub html: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// check.<key>
    pub key: &'static str,
    /// pass / warning / fail
    pub status: &'static str,
    /// 详情（已本地化或含占位参数的字符串由前端组装；这里直接给英文事实描述）
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub checks: Vec<Check>,
    /// pass / warning / fail
    pub overall: &'static str,
    pub counts: Counts,
    pub internal_links: usize,
    pub external_links: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub pass: usize,
    pub warning: usize,
    pub fail: usize,
}

/// 大小写不敏感提取第一个 <tag ...>…</tag> 的内部文本
fn tag_text(html: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let lower = html.to_lowercase();
    let start = lower.find(&open)?;
    let content_start = lower[start..].find('>')? + start + 1;
    let close = format!("</{}", tag);
    let end = lower[content_start..].find(&close)? + content_start;
    Some(html[content_start..end].trim().to_owned())
}

/// 提取某 tag 的全部属性串（<tag …>）
fn tag_opens(html: &str, tag: &str) -> Vec<String> {
    let lower = html.to_lowercase();
    let open = format!("<{}", tag);
    let mut out = Vec::new();
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find(&open) {
        let abs = search_from + pos;
        let after = &lower[abs + open.len()..];
        let end = after
            .find('>')
            .map(|p| abs + open.len() + p)
            .unwrap_or(lower.len());
        out.push(html[abs..end.min(html.len())].to_owned());
        search_from = end;
    }
    out
}

fn attr_value(open_tag: &str, attr: &str) -> Option<String> {
    let lower = open_tag.to_lowercase();
    let marker = format!("{}=", attr);
    let pos = lower.find(&marker)?;
    let after = &open_tag[pos + marker.len()..];
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = after[1..].find(quote)? + 1;
    Some(after[1..end].to_owned())
}

fn count_tag(html: &str, tag: &str) -> usize {
    let lower = html.to_lowercase();
    let open = format!("<{}", tag);
    lower.matches(&open).count()
}

fn meta_content(html: &str, name: &str) -> Option<String> {
    for open_tag in tag_opens(html, "meta") {
        let name_attr =
            attr_value(&open_tag, "name").or_else(|| attr_value(&open_tag, "property"))?;
        if name_attr.eq_ignore_ascii_case(name) {
            return attr_value(&open_tag, "content");
        }
    }
    None
}

pub fn audit(args: Args) -> PluginResult<Output> {
    if args.html.trim().is_empty() {
        return Err(PluginError::new("seo.empty_html"));
    }
    if args.html.len() > MAX_HTML {
        return Err(PluginError::new("seo.too_large").with("max", MAX_HTML));
    }
    let mut checks: Vec<Check> = Vec::new();
    // title
    match tag_text(&args.html, "title") {
        Some(title) if title.is_empty() => checks.push(Check {
            key: "title",
            status: "fail",
            detail: "empty".into(),
        }),
        Some(title) => {
            let len = title.chars().count();
            if len > 60 {
                checks.push(Check {
                    key: "title",
                    status: "warning",
                    detail: format!("len:{len}"),
                });
            } else {
                checks.push(Check {
                    key: "title",
                    status: "pass",
                    detail: format!("len:{len}"),
                });
            }
        }
        None => checks.push(Check {
            key: "title",
            status: "fail",
            detail: "missing".into(),
        }),
    }
    // meta description
    match meta_content(&args.html, "description") {
        Some(desc) if desc.chars().count() > 160 => checks.push(Check {
            key: "description",
            status: "warning",
            detail: format!("len:{}", desc.chars().count()),
        }),
        Some(_) => checks.push(Check {
            key: "description",
            status: "pass",
            detail: "present".into(),
        }),
        None => checks.push(Check {
            key: "description",
            status: "fail",
            detail: "missing".into(),
        }),
    }
    // H1 唯一性
    let h1_count = count_tag(&args.html, "h1");
    checks.push(Check {
        key: "h1",
        status: if h1_count == 1 { "pass" } else { "warning" },
        detail: format!("count:{h1_count}"),
    });
    // img alt
    let imgs = tag_opens(&args.html, "img");
    let missing_alt = imgs
        .iter()
        .filter(|tag| attr_value(tag, "alt").is_none())
        .count();
    checks.push(Check {
        key: "img_alt",
        status: if imgs.is_empty() || missing_alt == 0 {
            "pass"
        } else {
            "warning"
        },
        detail: format!("missing:{missing_alt}/{}", imgs.len()),
    });
    // canonical
    checks.push(Check {
        key: "canonical",
        status: if tag_opens(&args.html, "link").iter().any(|tag| {
            attr_value(tag, "rel")
                .map(|r| r.eq_ignore_ascii_case("canonical"))
                .unwrap_or(false)
        }) {
            "pass"
        } else {
            "warning"
        },
        detail: "present".into(),
    });
    // Open Graph
    let og_count = ["og:title", "og:description", "og:image"]
        .iter()
        .filter(|name| meta_content(&args.html, name).is_some())
        .count();
    checks.push(Check {
        key: "open_graph",
        status: if og_count == 3 { "pass" } else { "warning" },
        detail: format!("present:{og_count}/3"),
    });
    // viewport 与 lang
    let has_viewport = tag_opens(&args.html, "meta").iter().any(|tag| {
        attr_value(tag, "name")
            .map(|n| n.eq_ignore_ascii_case("viewport"))
            .unwrap_or(false)
    });
    checks.push(Check {
        key: "viewport",
        status: if has_viewport { "pass" } else { "warning" },
        detail: "present".into(),
    });
    let has_lang = tag_opens(&args.html, "html")
        .iter()
        .any(|tag| attr_value(tag, "lang").is_some());
    checks.push(Check {
        key: "lang",
        status: if has_lang { "pass" } else { "warning" },
        detail: "present".into(),
    });
    // 链接统计
    let links = tag_opens(&args.html, "a");
    let internal = links
        .iter()
        .filter(|tag| {
            attr_value(tag, "href")
                .map(|h| h.starts_with('/') || h.starts_with('#'))
                .unwrap_or(false)
        })
        .count();
    let external = links.len().saturating_sub(internal);
    // 汇总
    let pass = checks.iter().filter(|c| c.status == "pass").count();
    let warning = checks.iter().filter(|c| c.status == "warning").count();
    let fail = checks.iter().filter(|c| c.status == "fail").count();
    let overall = if fail > 0 {
        "fail"
    } else if warning > 0 {
        "warning"
    } else {
        "pass"
    };
    Ok(Output {
        checks,
        overall,
        counts: Counts {
            pass,
            warning,
            fail,
        },
        internal_links: internal,
        external_links: external,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
