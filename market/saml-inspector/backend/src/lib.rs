//! SAML 消息解码与上下文检查后端：识别输入形态（原始 XML / HTTP-POST
//! base64(±deflate) / HTTP-Redirect 查询串），解出 XML 并提取关键节点
//! （Issuer/ACS/Audience/Conditions/NameID/StatusCode），可对照期望配置
//! 输出错位项。签名验签首版不含（只标记是否含 Signature 节点）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct SamlInspector {
    manifest: Manifest,
}

impl Default for SamlInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for SamlInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "decode" => to_value(decode(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(SamlInspector);

const MAX_INPUT: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 原始 XML、POST 的 base64 文本或 Redirect 绑定的完整查询串/URL
    pub input: String,
    /// 期望的 ACS URL（可选，比对 AssertionConsumerServiceURL/Destination）
    #[serde(default)]
    pub expected_acs: Option<String>,
    /// 期望的 Audience（可选）
    #[serde(default)]
    pub expected_audience: Option<String>,
    /// 当前时间（ISO-8601，可选；提供时校验 Conditions 时间窗）
    #[serde(default)]
    pub now: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// issue.<key>
    pub key: &'static str,
    pub detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// xml / post / redirect
    pub binding: &'static str,
    /// 解压/解码后的 XML 文本
    pub xml: String,
    pub relay_state: Option<String>,
    #[serde(flatten)]
    pub doc: Document,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// AuthnRequest / Response / LogoutRequest / LogoutResponse / 其他
    pub root: String,
    pub id: Option<String>,
    pub version: Option<String>,
    pub issue_instant: Option<String>,
    pub destination: Option<String>,
    pub issuer: Option<String>,
    pub status_code: Option<String>,
    pub status_message: Option<String>,
    pub acs: Option<String>,
    pub not_before: Option<String>,
    pub not_on_or_after: Option<String>,
    pub audiences: Vec<String>,
    pub name_id: Option<String>,
    pub session_index: Option<String>,
    pub signed: bool,
}

/// 标准 base64 解码（容忍空白与 URL-safe 变体）
fn base64_decode(text: &str) -> PluginResult<Vec<u8>> {
    let mut table = [255u8; 256];
    for (index, ch) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*ch as usize] = index as u8;
    }
    table[b'-' as usize] = 62;
    table[b'_' as usize] = 63;
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for ch in text.chars() {
        if ch.is_whitespace() || ch == '=' {
            continue;
        }
        if (ch as u32) > 255 {
            return Err(PluginError::new("saml.bad_base64"));
        }
        let value = table[ch as usize];
        if value == 255 {
            return Err(PluginError::new("saml.bad_base64"));
        }
        acc = (acc << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if bits >= 6 {
        return Err(PluginError::new("saml.bad_base64"));
    }
    Ok(out)
}

/// raw deflate 解压（Redirect 绑定使用 RFC 1951，无 zlib 头）
fn inflate_raw(data: &[u8]) -> PluginResult<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(4).min(8 * 1024 * 1024));
    let mut decompress = flate2::Decompress::new(false);
    decompress
        .decompress_vec(data, &mut out, flate2::FlushDecompress::Finish)
        .map_err(|e| PluginError::new("saml.bad_deflate").with("detail", e.to_string()))?;
    Ok(out)
}

/// 尝试 zlib 包装（POST + deflate 有 0x78 头），失败再试 raw
fn inflate_any(data: &[u8]) -> PluginResult<Vec<u8>> {
    if data.len() > 2 && data[0] == 0x78 {
        let mut out = Vec::with_capacity(data.len().saturating_mul(4).min(8 * 1024 * 1024));
        let mut decompress = flate2::Decompress::new(true);
        if decompress
            .decompress_vec(data, &mut out, flate2::FlushDecompress::Finish)
            .is_ok()
        {
            return Ok(out);
        }
    }
    inflate_raw(data)
}

/// percent-decode（+ 不转空格；查询串值里的 + 按空格处理由调用方决定）
fn percent_decode(text: &str, plus_as_space: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() + 1 && i + 2 < bytes.len() + 1 => {
                let hex = |b: u8| -> Option<u8> {
                    match b {
                        b'0'..=b'9' => Some(b - b'0'),
                        b'a'..=b'f' => Some(b - b'a' + 10),
                        b'A'..=b'F' => Some(b - b'A' + 10),
                        _ => None,
                    }
                };
                if i + 2 < bytes.len()
                    && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
                {
                    out.push(hi << 4 | lo);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn looks_like_xml(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with('<')
}

fn looks_like_query(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("samlrequest=") || lower.contains("samlresponse=")
}

/// 从查询串/URL 提取 SAMLRequest/SAMLResponse 值与 RelayState
fn parse_redirect(text: &str) -> PluginResult<(Vec<u8>, Option<String>)> {
    let query = text.split('?').next_back().unwrap_or(text);
    let mut saml: Option<Vec<u8>> = None;
    let mut relay = None;
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let key_lower = key.to_lowercase();
        match key_lower.as_str() {
            "samlrequest" | "samlresponse" => {
                let decoded = percent_decode(value, true);
                saml = Some(base64_decode(&decoded)?);
            }
            "relaystate" => {
                relay = Some(percent_decode(value, true));
            }
            _ => {}
        }
    }
    saml.map(|bytes| (bytes, relay)).ok_or_else(|| {
        PluginError::new("saml.missing_parameter").with("key", "SAMLRequest/SAMLResponse")
    })
}

/// 从 XML 文档提取关键字段
fn parse_document(xml: &str) -> PluginResult<Document> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| PluginError::new("saml.bad_xml").with("detail", e.to_string()))?;
    let root = doc.root_element();
    let root_name = root.tag_name().name().to_owned();
    let attr = |el: roxmltree::Node, name: &str| -> Option<String> {
        el.attributes()
            .find(|a| a.name() == name)
            .map(|a| a.value().to_owned())
    };
    let find_first = |name: &str| -> Option<roxmltree::Node> {
        root.descendants()
            .find(|n| n.node_type() == roxmltree::NodeType::Element && n.tag_name().name() == name)
    };
    let text_of = |node: Option<roxmltree::Node>| -> Option<String> {
        node.and_then(|n| n.text())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let status = find_first("StatusCode");
    let status_message = find_first("StatusMessage");
    let conditions = find_first("Conditions");
    let mut audiences = Vec::new();
    for node in root.descendants().filter(|n| {
        n.node_type() == roxmltree::NodeType::Element && n.tag_name().name() == "Audience"
    }) {
        if let Some(text) = node.text() {
            let text = text.trim();
            if !text.is_empty() {
                audiences.push(text.to_owned());
            }
        }
    }
    Ok(Document {
        root: root_name,
        id: attr(root, "ID"),
        version: attr(root, "Version"),
        issue_instant: attr(root, "IssueInstant"),
        destination: attr(root, "Destination"),
        issuer: text_of(find_first("Issuer")),
        status_code: status.and_then(|n| attr(n, "Value")),
        status_message: text_of(status_message),
        acs: attr(root, "AssertionConsumerServiceURL"),
        not_before: conditions.as_ref().and_then(|n| attr(*n, "NotBefore")),
        not_on_or_after: conditions.as_ref().and_then(|n| attr(*n, "NotOnOrAfter")),
        audiences,
        name_id: text_of(find_first("NameID")),
        session_index: find_first("AuthnStatement").and_then(|n| attr(n, "SessionIndex")),
        signed: root.descendants().any(|n| {
            n.node_type() == roxmltree::NodeType::Element && n.tag_name().name() == "Signature"
        }),
    })
}

/// ISO-8601 时间比较（同格式字符串按字典序近似比较；
/// 只有形如 2026-11-04T12:34:56Z 的 UTC 时间做可靠比较）
fn compare_instant(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let parse = |s: &str| -> Option<String> {
        let s = s.trim();
        let normalized = s.strip_suffix('Z').unwrap_or(s);
        // 简单形态校验：YYYY-MM-DDTHH:MM:SS(+frac)?，毫秒截断到 3 位
        if normalized.len() >= 19
            && normalized.as_bytes()[4] == b'-'
            && normalized.as_bytes()[10] == b'T'
        {
            Some(normalized.chars().take(19).collect())
        } else {
            None
        }
    };
    let (a, b) = (parse(a)?, parse(b)?);
    Some(a.cmp(&b))
}

pub fn decode(args: Args) -> PluginResult<Output> {
    let input = args.input.trim();
    if input.is_empty() {
        return Err(PluginError::new("saml.empty_input"));
    }
    if input.len() > MAX_INPUT {
        return Err(PluginError::new("saml.too_large").with("max", MAX_INPUT));
    }
    let (binding, xml_bytes, relay_state) = if looks_like_xml(input) {
        ("xml", input.as_bytes().to_vec(), None)
    } else if looks_like_query(input) {
        // Redirect 绑定：percent(base64(deflate(xml)))
        let (bytes, relay) = parse_redirect(input)?;
        let xml = inflate_any(&bytes)?;
        ("redirect", xml, relay)
    } else {
        let bytes = base64_decode(input)?;
        // POST 绑定可能 deflate 压缩：尝试解压，失败按原文处理
        match inflate_any(&bytes) {
            Ok(xml) => ("post", xml, None),
            Err(_) => ("post", bytes, None),
        }
    };
    let xml = String::from_utf8_lossy(&xml_bytes).to_string();
    if !looks_like_xml(&xml) {
        return Err(PluginError::new("saml.bad_xml").with("detail", "decoded payload is not XML"));
    }
    let doc = parse_document(&xml)?;
    let mut issues = Vec::new();
    if let Some(expected_acs) = args
        .expected_acs
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let actual = doc
            .acs
            .as_deref()
            .or(doc.destination.as_deref())
            .unwrap_or("");
        if actual.is_empty() {
            issues.push(Issue {
                key: "no_acs",
                detail: expected_acs.to_owned(),
            });
        } else if actual != expected_acs {
            issues.push(Issue {
                key: "acs_mismatch",
                detail: format!("{actual} != {expected_acs}"),
            });
        }
    }
    if let Some(expected_audience) = args
        .expected_audience
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        && !doc.audiences.iter().any(|a| a == expected_audience)
    {
        issues.push(Issue {
            key: "audience_mismatch",
            detail: doc.audiences.join(", "),
        });
    }
    if let Some(now) = args.now.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(not_before) = &doc.not_before
            && let Some(std::cmp::Ordering::Less) = compare_instant(now, not_before)
        {
            issues.push(Issue {
                key: "not_yet_valid",
                detail: format!("now {now} < NotBefore {not_before}"),
            });
        }
        if let Some(not_on_or_after) = &doc.not_on_or_after
            && let Some(std::cmp::Ordering::Greater) = compare_instant(now, not_on_or_after)
        {
            issues.push(Issue {
                key: "expired",
                detail: format!("now {now} > NotOnOrAfter {not_on_or_after}"),
            });
        }
    }
    if !doc.signed {
        issues.push(Issue {
            key: "unsigned",
            detail: String::new(),
        });
    }
    Ok(Output {
        binding,
        xml,
        relay_state,
        doc,
        issues,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
