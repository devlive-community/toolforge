//! 输入整理：从网址或带空格的列表中取出域名，转为 ASCII（国际化域名转 Punycode），
//! 按最长后缀匹配找到负责的 RDAP 服务，并生成批量查询计划。

use serde::{Deserialize, Serialize};
use tf_plugin_api::{PluginError, PluginResult};

use crate::bootstrap::Service;

/// 没有 RDAP 服务的顶级域改查 IANA 的顶级域记录
pub const IANA_HOST: &str = "rdap.iana.org";
/// 一次批量查询的上限，避免对注册局造成压力
pub const MAX_BATCH: usize = 500;

/// 整理单个输入：去掉协议、路径、端口、账号和末尾的点，小写并转 ASCII
pub fn normalize(raw: &str) -> Result<String, &'static str> {
    let mut text = raw.trim();
    if let Some((_, rest)) = text.split_once("://") {
        text = rest;
    }
    text = text.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((_, host)) = text.rsplit_once('@') {
        text = host;
    }
    // 端口：IPv6 地址不是域名，冒号后面全部去掉即可
    text = text.split(':').next().unwrap_or_default();
    let text = text.trim_end_matches('.');
    if text.is_empty() {
        return Err("domain.empty");
    }
    let ascii = idna::domain_to_ascii(text).map_err(|_| "domain.invalid")?;
    let labels: Vec<&str> = ascii.split('.').collect();
    let label_ok = |label: &&str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if labels.len() < 2 || ascii.len() > 253 || !labels.iter().all(label_ok) {
        return Err("domain.invalid");
    }
    // 顶级域不会是纯数字：排除 IPv4 地址
    if labels
        .last()
        .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("domain.invalid");
    }
    Ok(ascii)
}

/// 国际化域名的 Unicode 形式；与 ASCII 相同时返回 None
pub fn unicode_of(ascii: &str) -> Option<String> {
    let (unicode, result) = idna::domain_to_unicode(ascii);
    (result.is_ok() && unicode != ascii).then_some(unicode)
}

pub fn tld_of(ascii: &str) -> &str {
    ascii.rsplit('.').next().unwrap_or(ascii)
}

/// 按最长后缀匹配负责该域名的服务
pub fn route<'a>(ascii: &str, services: &'a [Service]) -> Option<&'a Service> {
    services
        .iter()
        .flat_map(|service| service.tlds.iter().map(move |tld| (tld, service)))
        .filter(|(tld, _)| ascii == tld.as_str() || ascii.ends_with(&format!(".{tld}")))
        .max_by_key(|(tld, _)| tld.len())
        .map(|(_, service)| service)
}

pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanArgs {
    pub input: String,
    #[serde(default)]
    pub services: Vec<Service>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub input: String,
    pub domain: Option<String>,
    pub unicode: Option<String>,
    /// 负责查询的 RDAP 服务器主机名：批量查询按它排队，同一主机一次只发一个请求
    pub host: Option<String>,
    /// 无法查询时的错误码
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub items: Vec<PlanItem>,
    /// 去掉的重复项数
    pub duplicates: usize,
}

/// 拆分批量输入（空白、逗号、分号分隔），去重并为每个域名找到查询主机
pub fn plan(args: PlanArgs) -> PluginResult<Plan> {
    let mut seen = std::collections::HashSet::new();
    let mut items = Vec::new();
    let mut duplicates = 0;
    for input in args
        .input
        .split([' ', '\t', '\n', '\r', ',', ';', '，', '；'])
        .filter(|s| !s.trim().is_empty())
    {
        let item = match normalize(input) {
            Ok(domain) => {
                if !seen.insert(domain.clone()) {
                    duplicates += 1;
                    continue;
                }
                let host = route(&domain, &args.services)
                    .and_then(|service| service.urls.first())
                    .map_or_else(|| IANA_HOST.to_owned(), |url| host_of(url));
                PlanItem {
                    input: input.to_owned(),
                    unicode: unicode_of(&domain),
                    domain: Some(domain),
                    host: Some(host),
                    error: None,
                }
            }
            Err(code) => PlanItem {
                input: input.to_owned(),
                domain: None,
                unicode: None,
                host: None,
                error: Some(code.to_owned()),
            },
        };
        items.push(item);
        if items.len() > MAX_BATCH {
            return Err(PluginError::new("domain.too_many").with("limit", MAX_BATCH));
        }
    }
    Ok(Plan { items, duplicates })
}

#[cfg(test)]
#[path = "domain_test.rs"]
mod tests;
