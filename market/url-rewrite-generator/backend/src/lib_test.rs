use super::*;
use serde_json::json;

fn one(rule: &str) -> Output {
    generate(Args {
        rules: vec![rule.into()],
        name_prefix: None,
    })
    .unwrap()
}

#[test]
fn single_digit_param() {
    let out = one("/product.php?id={id:d}|/product/{id}");
    let rule = &out.rules[0];
    assert_eq!(rule.static_regex, "^/product/([0-9]+)$");
    assert!(
        rule.nginx
            .starts_with("rewrite ^/product/([0-9]+)$ /product.php?id=$1 last;")
    );
    // 301：查询串整串匹配 + path 回填
    assert!(
        rule.nginx
            .contains("if ($args ~ \"^id=([0-9]+)$\") { return 301 /product/$1; }")
    );
    assert!(
        rule.apache
            .starts_with("RewriteRule ^/product/([0-9]+)$ /product.php?id=$1 [L]")
    );
    assert!(
        rule.apache
            .contains("RewriteCond %{QUERY_STRING} ^id=([0-9]+)$")
    );
    assert!(rule.iis.contains("<match url=\"^/product/([0-9]+)$\" />"));
    assert!(
        rule.iis
            .contains("<action type=\"Rewrite\" url=\"/product.php?id=$1\" />")
    );
}

#[test]
fn multi_params_in_order() {
    let out = one("/forum.php?fid={fid:d}&page={page:d}|/forum/{fid}-{page}");
    let rule = &out.rules[0];
    assert_eq!(rule.static_regex, "^/forum/([0-9]+)-([0-9]+)$");
    assert!(rule.nginx.contains("/forum.php?fid=$1&page=$2"));
    // 301 按动态查询串书写顺序
    assert!(rule.nginx.contains("^fid=([0-9]+)&page=([0-9]+)$"));
    assert!(rule.nginx.contains("return 301 /forum/$1-$2;"));
}

#[test]
fn any_segment_capture() {
    let out = one("/article.php?slug={slug}|/article/{slug}");
    let rule = &out.rules[0];
    assert_eq!(rule.static_regex, "^/article/([^/]+)$");
    assert!(rule.nginx.contains("/article.php?slug=$1"));
}

#[test]
fn optional_segment_regex() {
    let out = one("/news.php?id={id:d}|/news{?lang}/{id}");
    let rule = &out.rules[0];
    assert!(rule.static_regex.contains("(?:/([^/]+))?"));
    // 可选段占一个组：id 变成 $2
    assert!(rule.nginx.contains("/news.php?id=$2"));
}

#[test]
fn literal_only_rule() {
    let out = one("/old-page.html|/new-page");
    let rule = &out.rules[0];
    assert_eq!(rule.static_regex, "^/new-page$");
    assert!(
        rule.nginx
            .contains("rewrite ^/new-page$ /old-page.html last;")
    );
    // 无查询参数 → 无 301 块
    assert!(!rule.nginx.contains("if ($args"));
    assert!(!rule.apache.contains("RewriteCond"));
}

#[test]
fn regex_escaping_in_dynamic_path() {
    let out = one("/a.b.php?id={id:d}|/ab/{id}");
    // 动态 path 的点在 301 的 RewriteRule 中被转义
    assert!(out.rules[0].apache.contains("^a\\.b\\.php$"));
}

#[test]
fn batch_rules_merged_into_confs() {
    let out = generate(Args {
        rules: vec![
            "/product.php?id={id:d}|/product/{id}".into(),
            "/article.php?slug={slug}|/article/{slug}".into(),
        ],
        name_prefix: None,
    })
    .unwrap();
    assert_eq!(out.rules.len(), 2);
    assert!(out.nginx_conf.starts_with("# nginx\n"));
    assert_eq!(out.nginx_conf.matches("rewrite ").count(), 2);
    assert!(out.apache_conf.contains("RewriteEngine On"));
    assert!(out.iis_conf.starts_with("<rewrite>"));
}

#[test]
fn rejects_bad_rules() {
    // 缺分隔符
    assert!(
        generate(Args {
            rules: vec!["/product.php?id=123".into()],
            name_prefix: None,
        })
        .is_err()
    );
    // 空规则列表
    assert!(
        generate(Args {
            rules: vec![],
            name_prefix: None,
        })
        .is_err()
    );
    // 动态参数在静态形式中不存在
    assert!(
        generate(Args {
            rules: vec!["/a.php?x={y}|/b".into()],
            name_prefix: None,
        })
        .is_err()
    );
    // 空占位符
    assert!(
        generate(Args {
            rules: vec!["/a.php?id={}|/b/{}".into()],
            name_prefix: None,
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = UrlRewriteGenerator::default();
    let out = tool
        .call("generate", json!({"rules": ["/p.php?id={id:d}|/p/{id}"]}))
        .unwrap();
    assert_eq!(out["rules"].as_array().unwrap().len(), 1);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&UrlRewriteGenerator::default())
            .unwrap();
    assert_eq!(checked, 1);
}
