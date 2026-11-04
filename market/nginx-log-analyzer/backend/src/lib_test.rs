use super::*;
use serde_json::json;

const LOG: &str = "\
10.0.0.1 - - [10/Oct/2026:12:34:01 +0800] \"GET /index.html HTTP/1.1\" 200 1234 \"-\" \"Mozilla/5.0\" 0.05
10.0.0.2 - - [10/Oct/2026:12:34:05 +0800] \"GET /api/data HTTP/1.1\" 404 56 \"-\" \"curl/8.0\" 0.02
10.0.0.1 - - [10/Oct/2026:12:35:10 +0800] \"POST /api/submit HTTP/1.1\" 500 78 \"-\" \"Mozilla/5.0\" 2.50
bad line without format
";

fn analyze_sample() -> Output {
    analyze(Args {
        log: LOG.into(),
        slow_seconds: Some(1.0),
    })
    .unwrap()
}

#[test]
fn parses_lines_and_skips_bad() {
    let out = analyze_sample();
    assert_eq!(out.parsed, 3);
    assert_eq!(out.skipped, 1);
}

#[test]
fn aggregates_status_and_tops() {
    let out = analyze_sample();
    let status = out.status_counts.iter().find(|e| e.key == "200").unwrap();
    assert_eq!(status.count, 1);
    let class5 = out.status_classes.iter().find(|e| e.key == "5xx").unwrap();
    assert_eq!(class5.count, 1);
    let ip = out.top_ips.iter().find(|e| e.key == "10.0.0.1").unwrap();
    assert_eq!(ip.count, 2);
    let ua = out
        .top_uas
        .iter()
        .find(|e| e.key.contains("Mozilla"))
        .unwrap();
    assert_eq!(ua.count, 2);
}

#[test]
fn per_minute_series_sorted() {
    let out = analyze_sample();
    assert_eq!(out.per_minute.len(), 2);
    assert_eq!(out.per_minute[0].minute, "10/Oct/2026:12:34");
    assert_eq!(out.per_minute[0].requests, 2);
}

#[test]
fn slow_requests_above_threshold() {
    let out = analyze_sample();
    assert_eq!(out.slow_requests.len(), 1);
    assert_eq!(out.slow_requests[0].request_time, 2.5);
    assert_eq!(out.slow_requests[0].url, "/api/submit");
}

#[test]
fn validates_input() {
    let err = analyze(Args {
        log: "  \n".into(),
        slow_seconds: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginxlog.empty");
}

#[test]
fn dispatches_via_plugin() {
    let out = NginxLogAnalyzer::default()
        .call("analyze", json!({"log": LOG}))
        .unwrap();
    assert_eq!(out["parsed"], 3);
    assert_eq!(
        NginxLogAnalyzer::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&NginxLogAnalyzer::default()).unwrap();
    assert_eq!(checked, 1);
}
