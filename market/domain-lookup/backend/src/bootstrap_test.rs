use super::*;

#[test]
fn parses_services_and_normalizes_urls() {
    let body = br#"{
        "publication": "2026-12-02T20:00:03Z",
        "services": [
            [["COM", "net"], ["https://rdap.verisign.com/com/v1"]],
            [["kg"], ["http://rdap.cctld.kg/", "ftp://nope/"]],
            [["bad"], ["ftp://only/"]],
            [[], ["https://empty/"]]
        ]
    }"#;
    let (services, publication) = parse(body).unwrap();
    assert_eq!(publication.as_deref(), Some("2026-12-02T20:00:03Z"));
    assert_eq!(
        services,
        vec![
            Service {
                tlds: vec!["com".into(), "net".into()],
                urls: vec!["https://rdap.verisign.com/com/v1/".into()]
            },
            Service {
                tlds: vec!["kg".into()],
                urls: vec!["http://rdap.cctld.kg/".into()]
            },
        ]
    );
}

#[test]
fn rejects_files_without_services() {
    assert_eq!(parse(b"{}").unwrap_err().code, "bootstrap.bad_file");
    assert_eq!(parse(b"not json").unwrap_err().code, "bootstrap.bad_file");
    assert_eq!(
        parse(br#"{"services": []}"#).unwrap_err().code,
        "bootstrap.bad_file"
    );
}

#[test]
fn conditional_requests_send_validators_and_accept_304() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!(
        "http://127.0.0.1:{}/dns.json",
        server.server_addr().to_ip().unwrap().port()
    );
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let header = |name: &'static str| {
                request
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv(name))
                    .map(|h| h.value.to_string())
            };
            let response = if header("If-None-Match").as_deref() == Some("\"v1\"")
                && header("If-Modified-Since").is_some()
            {
                tiny_http::Response::from_string("").with_status_code(304)
            } else {
                tiny_http::Response::from_string(
                    r#"{"services":[[["com"],["https://r.example/"]]]}"#,
                )
                .with_header(tiny_http::Header::from_bytes("ETag", "\"v1\"").unwrap())
                .with_header(
                    tiny_http::Header::from_bytes("Last-Modified", "Wed, 02 Dec 2026 20:00:03 GMT")
                        .unwrap(),
                )
            };
            let _ = request.respond(response);
        }
    });
    let fresh = fetch_from(&url, BootstrapArgs::default()).unwrap();
    assert!(!fresh.not_modified);
    assert_eq!(fresh.services.len(), 1);
    assert_eq!(fresh.etag.as_deref(), Some("\"v1\""));
    let cached = fetch_from(
        &url,
        BootstrapArgs {
            etag: fresh.etag,
            last_modified: fresh.last_modified,
        },
    )
    .unwrap();
    assert!(cached.not_modified);
    assert!(cached.services.is_empty());
}
