use std::sync::{Arc, Mutex};

use serde_json::json;

use super::*;
use crate::parse::tests::{registrar_json, registry_json};

/// 路径前缀、状态码、响应体与响应头
type Route = (&'static str, u16, String, Vec<(&'static str, &'static str)>);

/// 本地 RDAP 服务器：按路径返回固定的状态码与内容，并记录收到的请求
fn serve(routes: Vec<Route>) -> (String, Arc<Mutex<Vec<String>>>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!(
        "http://127.0.0.1:{}/",
        server.server_addr().to_ip().unwrap().port()
    );
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let path = request.url().to_owned();
            log.lock().unwrap().push(path.clone());
            let (status, body, headers) = routes
                .iter()
                .find(|(prefix, ..)| path.starts_with(prefix))
                .map_or(
                    (404, String::new(), Vec::new()),
                    |(_, status, body, headers)| (*status, body.clone(), headers.clone()),
                );
            let mut response = tiny_http::Response::from_string(body).with_status_code(status);
            for (name, value) in headers {
                response =
                    response.with_header(tiny_http::Header::from_bytes(name, value).unwrap());
            }
            let _ = request.respond(response);
        }
    });
    (base, seen)
}

#[test]
fn found_domains_follow_the_registrar_link() {
    let (registrar_base, _) = serve(vec![(
        "/domain/",
        200,
        registrar_json().to_string(),
        vec![],
    )]);
    let mut registry = registry_json();
    registry["links"][1]["href"] = json!(format!("{registrar_base}domain/example.com"));
    let (base, seen) = serve(vec![(
        "/domain/example.com",
        200,
        registry.to_string(),
        vec![],
    )]);
    let Outcome::Found { info } = registry_lookup(&base) else {
        panic!("expected a record")
    };
    assert_eq!(info.sources.len(), 2);
    assert!(info.sources.iter().all(|s| s.error.is_none()));
    assert_eq!(info.redactions.len(), 2);
    assert_eq!(seen.lock().unwrap().as_slice(), ["/domain/example.com"]);
}

fn registry_lookup(base: &str) -> Outcome {
    registry("example.com", &[base.to_owned()], true).unwrap()
}

#[test]
fn registrar_failures_do_not_hide_the_registry_record() {
    let mut registry = registry_json();
    registry["links"][1]["href"] = json!("http://127.0.0.1:9/domain/example.com");
    let (base, _) = serve(vec![("/domain/", 200, registry.to_string(), vec![])]);
    let Outcome::Found { info } = registry_lookup(&base) else {
        panic!("expected a record")
    };
    assert_eq!(info.sources[1].error.as_deref(), Some("rdap.network"));
    assert_eq!(info.registrar.unwrap().iana_id.as_deref(), Some("292"));
}

#[test]
fn not_found_means_unregistered() {
    let (base, _) = serve(vec![]);
    let Outcome::NotFound { server } = registry_lookup(&base) else {
        panic!("expected not found")
    };
    assert_eq!(server, host_of(&base));
}

#[test]
fn rate_limits_carry_retry_after_and_forbidden_is_terminal() {
    let (limited, _) = serve(vec![(
        "/domain/",
        429,
        String::new(),
        vec![("Retry-After", "7")],
    )]);
    let error = registry("example.com", &[limited], false).unwrap_err();
    assert_eq!(error.code, "rdap.rate_limited");
    assert_eq!(error.params["retryAfter"], 7);

    let (forbidden, _) = serve(vec![("/domain/", 403, String::new(), vec![])]);
    let (backup, seen) = serve(vec![("/domain/", 200, registry_json().to_string(), vec![])]);
    // 403 不换地址重试
    assert_eq!(
        registry("example.com", &[forbidden, backup], false)
            .unwrap_err()
            .code,
        "rdap.forbidden"
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn server_errors_try_the_next_url_in_order() {
    let (broken, _) = serve(vec![("/domain/", 503, String::new(), vec![])]);
    let (garbled, _) = serve(vec![("/domain/", 200, "<html>".into(), vec![])]);
    let (working, _) = serve(vec![("/domain/", 200, registry_json().to_string(), vec![])]);
    let outcome = registry("example.com", &[broken.clone(), garbled, working], false).unwrap();
    assert!(matches!(outcome, Outcome::Found { .. }));
    let error = registry("example.com", &[broken], false).unwrap_err();
    assert_eq!(error.code, "rdap.failed");
    assert_eq!(error.params["status"], 503);
}

#[test]
fn tlds_without_rdap_use_the_iana_record() {
    let (iana, seen) = serve(vec![(
        "/domain/de",
        200,
        json!({ "ldhName": "de", "entities": [] }).to_string(),
        vec![],
    )]);
    let Outcome::NoRdap { tld: info } = tld("denic.de", &iana).unwrap() else {
        panic!("expected tld info")
    };
    assert_eq!(info.tld, "de");
    assert_eq!(seen.lock().unwrap().as_slice(), ["/domain/de"]);
    assert_eq!(tld("x.zz", &iana).unwrap_err().code, "domain.unknown_tld");
}

#[test]
fn retry_after_accepts_seconds_only() {
    let headers = |v: &str| vec![("retry-after".to_owned(), v.to_owned())];
    assert_eq!(retry_after(&headers("12")), Some(12));
    assert_eq!(retry_after(&headers("Wed, 21 Oct 2026 07:28:00 GMT")), None);
}
