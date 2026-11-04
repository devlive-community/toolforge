use super::*;
use serde_json::json;

#[test]
fn converts_apache_rewrite_to_nginx() {
    let out = convert(Args {
        source: "apache".into(),
        rules: "RewriteRule ^blog/(.*)$ /index.php?p=$1 [L]\nRewriteRule ^old$ /new [R=301,L]\n"
            .into(),
    })
    .unwrap();
    assert_eq!(out.target, "nginx");
    assert_eq!(out.rules.len(), 2);
    assert!(out.rules[0].converted.contains("last;"));
    assert!(out.rules[0].notes.contains(&"flag_l".to_string()));
    assert!(out.rules[1].converted.contains("permanent;"));
    // RewriteCond 被列为不支持
    let out = convert(Args {
        source: "apache".into(),
        rules: "RewriteCond %{REQUEST_FILENAME} !-f\nRewriteRule . /index.php [L]\n".into(),
    })
    .unwrap();
    assert!(out.unsupported.iter().any(|u| u.contains("file-existence")));
}

#[test]
fn converts_nginx_rewrite_to_apache() {
    let out = convert(Args {
        source: "nginx".into(),
        rules: "rewrite ^/old$ /new permanent;\nrewrite ^/blog/(.*)$ /index.php?p=$1 last;\n"
            .into(),
    })
    .unwrap();
    assert_eq!(out.target, "apache");
    assert!(
        out.rules[0]
            .converted
            .contains("RewriteRule ^/old$ /new [R=301,L]")
    );
    assert!(out.rules[1].notes.contains(&"flag_last".to_string()));
    // try_files 不支持
    let out = convert(Args {
        source: "nginx".into(),
        rules: "try_files $uri /index.html;\n".into(),
    })
    .unwrap();
    assert!(out.unsupported.iter().any(|u| u.contains("try_files")));
}

#[test]
fn validates_params() {
    let err = convert(Args {
        source: "iis".into(),
        rules: "x".into(),
    })
    .unwrap_err();
    assert_eq!(err.code, "rewrite.bad_source");
    let err = convert(Args {
        source: "apache".into(),
        rules: "  ".into(),
    })
    .unwrap_err();
    assert_eq!(err.code, "rewrite.empty_rules");
    let err = convert(Args {
        source: "apache".into(),
        rules: "x".repeat(300 * 1024),
    })
    .unwrap_err();
    assert_eq!(err.code, "rewrite.too_large");
}

#[test]
fn dispatches_via_plugin() {
    let out = RewriteConverter::default()
        .call(
            "convert",
            json!({"source": "apache", "rules": "RewriteRule ^a$ /b [L]"}),
        )
        .unwrap();
    assert_eq!(out["target"], "nginx");
    assert_eq!(
        RewriteConverter::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&RewriteConverter::default()).unwrap();
    assert_eq!(checked, 1);
}
