//! RDAP 请求：按引导文件中的地址依次尝试；404 表示注册局没有这个域名；
//! 429 带上 Retry-After 交给界面的队列退避重试，403 视为不可重试。
//! 注册局响应里有注册商 RDAP 链接时再查一次注册商，补充联系人与隐私信息。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{PluginError, PluginResult};
use tf_plugin_guest::net::{self, HttpRequest, HttpResponse};

use crate::bootstrap::{self, Service};
use crate::domain::{IANA_HOST, host_of, normalize, route, tld_of, unicode_of};
use crate::parse::{self, DomainInfo, Party, TldInfo};

const MAX_RDAP: u64 = 2 * 1024 * 1024;
const TIMEOUT_MS: u32 = 15_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupArgs {
    pub domain: String,
    /// 界面缓存的引导文件；为空时现取一份（命令行与 AI 调用）
    #[serde(default)]
    pub services: Option<Vec<Service>>,
    /// 是否再查注册商的 RDAP（批量查询时关闭以减少请求）
    #[serde(default)]
    pub follow_registrar: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Outcome {
    /// 注册局返回了域名记录
    Found { info: Box<DomainInfo> },
    /// 注册局没有这个域名：通常表示尚未注册
    NotFound { server: String },
    /// 该顶级域没有 RDAP 服务，只能给出 IANA 的顶级域信息
    NoRdap { tld: Box<TldInfo> },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    pub domain: String,
    pub unicode: Option<String>,
    pub result: Outcome,
}

pub fn get(url: &str, headers: Vec<(String, String)>, max_body: u64) -> PluginResult<HttpResponse> {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers,
        body: None,
        timeout_ms: TIMEOUT_MS,
        follow_redirects: true,
        max_redirects: 5,
        use_proxy: true,
        max_body,
    };
    net::send(&request, None)
}

pub fn header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim().to_owned())
}

/// Retry-After 的秒数形式；HTTP 日期形式交给界面按默认退避处理
pub fn retry_after(headers: &[(String, String)]) -> Option<u64> {
    header(headers, "retry-after")?.parse().ok()
}

/// 取一个 RDAP 对象；404 返回 None
pub fn fetch_json(url: &str) -> PluginResult<Option<Value>> {
    let host = host_of(url);
    let accept = (
        "Accept".to_owned(),
        "application/rdap+json, application/json;q=0.9".to_owned(),
    );
    let response = get(url, vec![accept], MAX_RDAP).map_err(|e| {
        PluginError::new("rdap.network")
            .with("host", host.as_str())
            .with("detail", e.code)
    })?;
    match response.status {
        200..=299 => serde_json::from_slice(&response.body)
            .map(Some)
            .map_err(|_| PluginError::new("rdap.bad_response").with("host", host.as_str())),
        404 => Ok(None),
        429 => {
            let mut error = PluginError::new("rdap.rate_limited").with("host", host.as_str());
            if let Some(seconds) = retry_after(&response.headers) {
                error = error.with("retryAfter", seconds);
            }
            Err(error)
        }
        403 => Err(PluginError::new("rdap.forbidden").with("host", host.as_str())),
        status => Err(PluginError::new("rdap.failed")
            .with("host", host.as_str())
            .with("status", status)),
    }
}

/// 换一个地址可能成功的错误：网络故障、服务器错误与无法解析的响应
fn worth_next_url(error: &PluginError) -> bool {
    match error.code.as_str() {
        "rdap.network" | "rdap.bad_response" => true,
        "rdap.failed" => error
            .params
            .get("status")
            .and_then(Value::as_u64)
            .is_some_and(|s| s >= 500),
        _ => false,
    }
}

pub fn lookup(args: LookupArgs) -> PluginResult<Lookup> {
    let domain = normalize(&args.domain)
        .map_err(|code| PluginError::new(code).with("input", args.domain.as_str()))?;
    let services = match args.services {
        Some(services) if !services.is_empty() => services,
        _ => bootstrap::fetch(bootstrap::BootstrapArgs::default())?.services,
    };
    let result = match route(&domain, &services) {
        Some(service) => registry(
            &domain,
            &service.urls,
            args.follow_registrar.unwrap_or(true),
        )?,
        None => tld(&domain, &format!("https://{IANA_HOST}/"))?,
    };
    Ok(Lookup {
        unicode: unicode_of(&domain),
        domain,
        result,
    })
}

/// 查注册局：地址按顺序尝试，网络或服务器错误时换下一个
pub fn registry(domain: &str, urls: &[String], follow_registrar: bool) -> PluginResult<Outcome> {
    let mut last = None;
    for base in urls {
        let url = format!("{base}domain/{domain}");
        match fetch_json(&url) {
            Ok(Some(value)) => {
                let mut info = parse::domain(&value, Party::Registry, &url);
                if follow_registrar && let Some(link) = parse::registrar_link(&value, &url) {
                    match fetch_json(&link) {
                        Ok(Some(registrar)) => parse::merge_registrar(&mut info, &registrar, &link),
                        Ok(None) => {
                            info.note_source(Party::Registrar, &link, Some("rdap.not_found"))
                        }
                        Err(error) => info.note_source(Party::Registrar, &link, Some(&error.code)),
                    }
                }
                return Ok(Outcome::Found {
                    info: Box::new(info),
                });
            }
            Ok(None) => {
                return Ok(Outcome::NotFound {
                    server: host_of(&url),
                });
            }
            Err(error) if worth_next_url(&error) => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| PluginError::new("rdap.no_server")))
}

/// 没有 RDAP 服务的顶级域：查 IANA 的顶级域记录（管理机构、注册信息网址、DNS 服务器）
pub fn tld(domain: &str, iana_base: &str) -> PluginResult<Outcome> {
    let tld = tld_of(domain);
    let url = format!("{iana_base}domain/{tld}");
    match fetch_json(&url)? {
        Some(value) => Ok(Outcome::NoRdap {
            tld: Box::new(parse::tld(tld, &value)),
        }),
        None => Err(PluginError::new("domain.unknown_tld").with("tld", tld)),
    }
}

#[cfg(test)]
#[path = "rdap_test.rs"]
mod tests;
