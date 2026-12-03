//! IANA 的 RDAP 引导文件（dns.json）：顶级域 → RDAP 服务地址。
//! 用条件请求（ETag / If-Modified-Since）刷新，未变化时服务器返回 304，不重复下载。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{PluginError, PluginResult};

use crate::rdap::{get, header};

pub const BOOTSTRAP_URL: &str = "https://data.iana.org/rdap/dns.json";
const MAX_BOOTSTRAP: u64 = 4 * 1024 * 1024;

/// 一组共享 RDAP 服务的顶级域；`urls` 按引导文件中的顺序依次尝试
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Service {
    pub tlds: Vec<String>,
    pub urls: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapArgs {
    /// 上次响应的 ETag 与 Last-Modified，用于条件请求
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_modified: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    /// 服务器确认缓存仍然有效（304）；此时 services 为空，继续用缓存
    pub not_modified: bool,
    pub services: Vec<Service>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// 引导文件自身的发布时间
    pub publication: Option<String>,
}

pub fn fetch(args: BootstrapArgs) -> PluginResult<Bootstrap> {
    fetch_from(BOOTSTRAP_URL, args)
}

pub fn fetch_from(url: &str, args: BootstrapArgs) -> PluginResult<Bootstrap> {
    let mut headers = vec![("Accept".to_owned(), "application/json".to_owned())];
    if let Some(etag) = args.etag.filter(|v| !v.is_empty()) {
        headers.push(("If-None-Match".to_owned(), etag));
    }
    if let Some(date) = args.last_modified.filter(|v| !v.is_empty()) {
        headers.push(("If-Modified-Since".to_owned(), date));
    }
    let host = crate::domain::host_of(url);
    let response = get(url, headers, MAX_BOOTSTRAP)
        .map_err(|e| PluginError::new("bootstrap.failed").with("detail", e.code))?;
    let etag = header(&response.headers, "etag");
    let last_modified = header(&response.headers, "last-modified");
    match response.status {
        304 => Ok(Bootstrap {
            not_modified: true,
            services: Vec::new(),
            etag,
            last_modified,
            publication: None,
        }),
        200 => {
            let (services, publication) = parse(&response.body)?;
            Ok(Bootstrap {
                not_modified: false,
                services,
                etag,
                last_modified,
                publication,
            })
        }
        status => {
            Err(PluginError::new("bootstrap.failed")
                .with("detail", format!("HTTP {status} ({host})")))
        }
    }
}

/// 解析 dns.json；只保留 http(s) 地址，地址统一以 `/` 结尾，顶级域转小写
pub fn parse(body: &[u8]) -> PluginResult<(Vec<Service>, Option<String>)> {
    let bad = || PluginError::new("bootstrap.bad_file");
    let value: Value = serde_json::from_slice(body).map_err(|_| bad())?;
    let entries = value
        .get("services")
        .and_then(Value::as_array)
        .ok_or_else(bad)?;
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let services = entries
        .iter()
        .filter_map(|entry| {
            let pair = entry.as_array()?;
            let tlds: Vec<String> = strings(pair.first()?)
                .into_iter()
                .map(|t| t.trim().trim_matches('.').to_ascii_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
            let urls: Vec<String> = strings(pair.get(1)?)
                .into_iter()
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                .map(|u| if u.ends_with('/') { u } else { format!("{u}/") })
                .collect();
            (!tlds.is_empty() && !urls.is_empty()).then_some(Service { tlds, urls })
        })
        .collect::<Vec<_>>();
    if services.is_empty() {
        return Err(bad());
    }
    let publication = value
        .get("publication")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok((services, publication))
}

#[cfg(test)]
#[path = "bootstrap_test.rs"]
mod tests;
