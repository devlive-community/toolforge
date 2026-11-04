//! Nginx combined 日志分析后端：状态码分布、Top IP/URL/UA、按分钟 QPS、
//! 慢请求清单（request_time ≥ 阈值）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct NginxLogAnalyzer {
    manifest: Manifest,
}

impl Default for NginxLogAnalyzer {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for NginxLogAnalyzer {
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

tf_plugin_guest::export_plugin!(NginxLogAnalyzer);

const MAX_LINES: usize = 100_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 日志文本（combined 格式，每行一条）
    pub log: String,
    /// 慢请求阈值秒（默认 1.0）
    #[serde(default)]
    pub slow_seconds: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopEntry {
    pub key: String,
    pub count: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Minute {
    pub minute: String,
    pub requests: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlowEntry {
    pub line: usize,
    pub ip: String,
    pub url: String,
    pub status: u16,
    pub request_time: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub parsed: usize,
    pub skipped: usize,
    pub status_counts: Vec<TopEntry>,
    pub top_ips: Vec<TopEntry>,
    pub top_urls: Vec<TopEntry>,
    pub top_uas: Vec<TopEntry>,
    pub per_minute: Vec<Minute>,
    pub slow_requests: Vec<SlowEntry>,
    pub total_bytes: u64,
    /// 2xx/3xx/4xx/5xx 计数
    pub status_classes: Vec<TopEntry>,
}

/// combined: $remote_addr - $remote_user [$time] "$request" $status $bytes "$referer" "$ua"
/// request_time 可能附加在行尾（$request_time $upstream_time）
fn parse_line(line: &str) -> Option<(String, String, u16, u64, String, Option<f64>)> {
    let rest = line.trim();
    let ip_end = rest.find(' ')?;
    let ip = rest[..ip_end].to_owned();
    let rest = rest[ip_end + 1..].trim_start();
    // "- user [" 或 "- ["
    let bracket = rest.find('[')?;
    let rest = &rest[bracket + 1..];
    let time_end = rest.find(']')?;
    let time = rest[..time_end].to_owned();
    let rest = rest[time_end + 1..].trim_start();
    let quote = rest.strip_prefix('"')?;
    let req_end = quote.find("\" ")?;
    let request = quote[..req_end].to_owned();
    let rest = &quote[req_end + 2..];
    let mut fields = rest.split(' ');
    let status: u16 = fields.next()?.parse().ok()?;
    let bytes: u64 = match fields.next()? {
        "-" => 0,
        n => n.parse().ok()?,
    };
    // 剩余部分里找可选的 request_time（最后一个数字字段）
    let request_time = rest
        .rsplit(' ')
        .next()
        .and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|v| *v > 0.0 && *v < 3600.0);
    let url = request.split(' ').nth(1).unwrap_or("-").to_owned();
    Some((ip, url, status, bytes, time, request_time))
}

pub fn analyze(args: Args) -> PluginResult<Output> {
    if args.log.trim().is_empty() {
        return Err(PluginError::new("nginxlog.empty"));
    }
    if args.log.len() > 16 * 1024 * 1024 {
        return Err(PluginError::new("nginxlog.too_large").with("max", 16 * 1024 * 1024));
    }
    let slow_threshold = args.slow_seconds.unwrap_or(1.0);
    let mut parsed = 0usize;
    let mut skipped = 0usize;
    let mut status_counts: std::collections::HashMap<String, u64> =
        std::collections::HashMap::new();
    let mut ips: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut urls: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut uas: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut minutes: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut slow = Vec::new();
    let mut total_bytes = 0u64;
    for (index, line) in args.log.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((ip, url, status, bytes, time, request_time)) = parse_line(line) else {
            skipped += 1;
            continue;
        };
        parsed += 1;
        if parsed > MAX_LINES {
            break;
        }
        total_bytes += bytes;
        *status_counts.entry(status.to_string()).or_insert(0) += 1;
        *ips.entry(ip.clone()).or_insert(0) += 1;
        *urls.entry(url.clone()).or_insert(0) += 1;
        // UA：combined 的最后引号段（"referer" "ua"）
        if let Some(ua_open) = line.rfind("\"") {
            let before = &line[..ua_open];
            if let Some(referer_close) = before.rfind('"') {
                let ua = line[referer_close + 1..ua_open].to_owned();
                *uas.entry(ua).or_insert(0) += 1;
            }
        }
        // 分钟粒度：[10/Oct/2026:12:34:56 +0800] → 10/Oct/2026:12:34
        if let Some(colon) = time.find(':') {
            let date = &time[..colon];
            if let Some(h_start) = time[colon + 1..].find(':') {
                let hour = &time[colon + 1..colon + 1 + h_start];
                let rest = &time[colon + 1 + h_start + 1..];
                let minute = rest.split(':').next().unwrap_or("");
                *minutes
                    .entry(format!("{date}:{hour}:{minute}"))
                    .or_insert(0) += 1;
            }
        }
        if let Some(rt) = request_time
            && rt >= slow_threshold
        {
            slow.push(SlowEntry {
                line: index + 1,
                ip,
                url,
                status,
                request_time: rt,
            });
        }
    }
    let top = |map: &std::collections::HashMap<String, u64>| -> Vec<TopEntry> {
        let mut entries: Vec<TopEntry> = map
            .iter()
            .map(|(k, c)| TopEntry {
                key: k.clone(),
                count: *c,
            })
            .collect();
        entries.sort_by(|a, b| b.count.cmp(&a.count).then(a.key.cmp(&b.key)));
        entries.truncate(10);
        entries
    };
    let mut status_classes: std::collections::HashMap<String, u64> =
        std::collections::HashMap::new();
    for (status, count) in &status_counts {
        let class = status
            .chars()
            .next()
            .map(|c| format!("{}xx", c))
            .unwrap_or_default();
        *status_classes.entry(class).or_insert(0) += count;
    }
    let mut per_minute: Vec<Minute> = minutes
        .into_iter()
        .map(|(minute, requests)| Minute { minute, requests })
        .collect();
    per_minute.sort_by(|a, b| a.minute.cmp(&b.minute));
    Ok(Output {
        parsed,
        skipped,
        status_counts: top(&status_counts),
        top_ips: top(&ips),
        top_urls: top(&urls),
        top_uas: top(&uas),
        per_minute,
        slow_requests: slow,
        total_bytes,
        status_classes: top(&status_classes),
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
