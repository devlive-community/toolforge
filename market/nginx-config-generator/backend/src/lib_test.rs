use super::*;
use serde_json::json;

#[test]
fn generates_proxy_with_websocket() {
    let out = generate(Args {
        scenario: "proxy".into(),
        listen: 80,
        server_names: "example.com".into(),
        upstream: Some("http://127.0.0.1:3000".into()),
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: true,
        validate: None,
    })
    .unwrap();
    assert!(out.config.contains("proxy_pass http://127.0.0.1:3000;"));
    assert!(out.config.contains("Upgrade $http_upgrade"));
    assert!(out.config.contains("listen 80;"));
}

#[test]
fn https_requires_cert_and_key() {
    let err = generate(Args {
        scenario: "proxy".into(),
        listen: 443,
        server_names: "example.com".into(),
        upstream: Some("http://127.0.0.1:3000".into()),
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: true,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginx.missing_cert");
    let out = generate(Args {
        scenario: "proxy".into(),
        listen: 443,
        server_names: "example.com".into(),
        upstream: Some("http://127.0.0.1:3000".into()),
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: true,
        cert_path: Some("/etc/ssl/a.pem".into()),
        key_path: Some("/etc/ssl/a.key".into()),
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap();
    assert!(out.config.contains("ssl_certificate     /etc/ssl/a.pem;"));
}

#[test]
fn static_site_and_load_balance() {
    let out = generate(Args {
        scenario: "static".into(),
        listen: 80,
        server_names: "site.com".into(),
        upstream: None,
        upstream_servers: vec![],
        balance: None,
        root: Some("/var/www".into()),
        https: false,
        cert_path: None,
        key_path: None,
        gzip: true,
        websocket: false,
        validate: None,
    })
    .unwrap();
    assert!(out.config.contains("root /var/www;"));
    assert!(out.config.contains("try_files $uri $uri/ /index.html;"));
    assert!(out.config.contains("gzip on;"));

    let out = generate(Args {
        scenario: "load_balance".into(),
        listen: 80,
        server_names: "api.com".into(),
        upstream: None,
        upstream_servers: vec!["10.0.0.1:8080".into(), "10.0.0.2:8080".into()],
        balance: Some("least_conn".into()),
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap();
    assert!(out.config.contains("upstream backend {"));
    assert!(out.config.contains("least_conn;"));
}

#[test]
fn validates_params() {
    let err = generate(Args {
        scenario: "proxy".into(),
        listen: 80,
        server_names: String::new(),
        upstream: Some("http://x".into()),
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginx.empty_server_names");
    let err = generate(Args {
        scenario: "proxy".into(),
        listen: 80,
        server_names: "x.com".into(),
        upstream: Some("127.0.0.1:3000".into()),
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginx.bad_upstream");
    let err = generate(Args {
        scenario: "proxy".into(),
        listen: 80,
        server_names: "x.com".into(),
        upstream: None,
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginx.missing_upstream");
    let err = generate(Args {
        scenario: "unknown".into(),
        listen: 80,
        server_names: "x.com".into(),
        upstream: None,
        upstream_servers: vec![],
        balance: None,
        root: None,
        https: false,
        cert_path: None,
        key_path: None,
        gzip: false,
        websocket: false,
        validate: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "nginx.bad_scenario");
}

#[test]
fn dispatches_via_plugin() {
    let out = NginxConfigGenerator::default()
        .call(
            "generate",
            json!({"scenario": "static", "listen": 80, "serverNames": "a.com", "root": "/srv"}),
        )
        .unwrap();
    assert!(out["config"].as_str().unwrap().contains("root /srv;"));
    assert_eq!(
        NginxConfigGenerator::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&NginxConfigGenerator::default())
            .unwrap();
    assert_eq!(checked, 1);
}
