use super::*;
use serde_json::json;

const GOOD_HTML: &str = r#"<html lang="zh_CN"><head><title>Good Page Title</title>
<meta name="description" content="A good description">
<link rel="canonical" href="https://e.com/x">
<meta property="og:title" content="t"><meta property="og:description" content="d"><meta property="og:image" content="i">
<meta name="viewport" content="width=device-width"></head>
<body><h1>Only H1</h1><img src="a.png" alt="a"><a href="/x">in</a><a href="https://e.com">out</a></body></html>"#;

#[test]
fn good_html_passes() {
    let out = audit(Args {
        html: GOOD_HTML.into(),
    })
    .unwrap();
    assert_eq!(out.overall, "pass");
    assert_eq!(out.counts.fail, 0);
    assert_eq!(out.internal_links, 1);
    assert_eq!(out.external_links, 1);
}

#[test]
fn flags_missing_title_and_h1() {
    let out = audit(Args {
        html: "<html><body><h1></h1><h1>dup</h1><img src=\"x\"></body></html>".into(),
    })
    .unwrap();
    let title = out.checks.iter().find(|c| c.key == "title").unwrap();
    assert_eq!(title.status, "fail");
    let h1 = out.checks.iter().find(|c| c.key == "h1").unwrap();
    assert_eq!(h1.status, "warning", "2 H1 tags");
    assert!(out.counts.fail >= 1);
}

#[test]
fn warns_on_long_title_and_missing_alt() {
    let long_title = "T".repeat(70);
    let html = format!(
        "<html><title>{long_title}</title><img src=\"x\"><img src=\"y\" alt=\"ok\"></html>"
    );
    let out = audit(Args { html }).unwrap();
    let title = out.checks.iter().find(|c| c.key == "title").unwrap();
    assert_eq!(title.status, "warning");
    assert!(title.detail.contains("len:70"));
    let alt = out.checks.iter().find(|c| c.key == "img_alt").unwrap();
    assert_eq!(alt.status, "warning");
    assert!(alt.detail.contains("missing:1/2"));
}

#[test]
fn validates_input() {
    let err = audit(Args { html: "   ".into() }).unwrap_err();
    assert_eq!(err.code, "seo.empty_html");
    let err = audit(Args {
        html: "x".repeat(MAX_HTML + 1),
    })
    .unwrap_err();
    assert_eq!(err.code, "seo.too_large");
}

#[test]
fn dispatches_via_plugin() {
    let out = SeoAuditor::default()
        .call("audit", json!({"html": GOOD_HTML}))
        .unwrap();
    assert_eq!(out["overall"], "pass");
    assert_eq!(
        SeoAuditor::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&SeoAuditor::default()).unwrap();
    assert_eq!(checked, 1);
}
