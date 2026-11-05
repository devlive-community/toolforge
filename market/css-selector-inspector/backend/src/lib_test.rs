use super::*;
use serde_json::json;

fn analyze_one(selector: &str) -> Output {
    analyze(Args {
        selector: selector.into(),
    })
    .unwrap()
}

#[test]
fn id_class_type_specificity() {
    let out = analyze_one("#app .list > li.active");
    assert_eq!(out.specificity, [1, 2, 1]);
    assert_eq!(out.compounds.len(), 3);
    assert_eq!(out.compounds[1].combinator, "descendant");
    assert_eq!(out.compounds[2].combinator, "child");
    assert_eq!(out.equals, "other");
}

#[test]
fn pseudo_classes_and_elements() {
    let out = analyze_one("a:hover::before");
    assert_eq!(out.specificity, [0, 1, 2]);
    let simples = &out.compounds[0].simples;
    assert_eq!(simples[0].kind, SimpleKind::Type);
    assert_eq!(simples[1].kind, SimpleKind::PseudoClass);
    assert_eq!(simples[2].kind, SimpleKind::PseudoElement);
}

#[test]
fn attribute_selector_counts_as_class() {
    let out = analyze_one("input[type=text]:disabled");
    assert_eq!(out.specificity, [0, 2, 1]);
}

#[test]
fn not_takes_highest_argument_specificity() {
    let out = analyze_one("li:not(#main)");
    assert_eq!(out.specificity, [1, 0, 1]);
    assert_eq!(
        out.compounds[0].simples[1].argument.as_deref(),
        Some("#main")
    );

    let out = analyze_one(":not(.a, .b.c)");
    // 参数里最高的是 .b.c = (0,2,0)
    assert_eq!(out.specificity, [0, 2, 0]);
}

#[test]
fn descendant_and_sibling_combinators() {
    let out = analyze_one("ul > li + a ~ span");
    let combinators: Vec<_> = out.compounds.iter().map(|c| c.combinator).collect();
    assert_eq!(
        combinators,
        vec!["none", "child", "next-sibling", "sibling"]
    );
    assert_eq!(out.specificity, [0, 0, 4]);
}

#[test]
fn universal_selector_has_zero_weight() {
    let out = analyze_one("div > *");
    assert_eq!(out.specificity, [0, 0, 1]);
    assert!(out.warnings.iter().any(|w| w.key == "universal_selector"));
}

#[test]
fn warnings_for_tag_with_id_and_depth() {
    let out = analyze_one("div#app .a .b .c");
    assert!(out.warnings.iter().any(|w| w.key == "tag_with_id"));
    assert!(out.warnings.iter().any(|w| w.key == "deep_nesting"));
}

#[test]
fn rejects_bad_selectors() {
    assert!(
        analyze(Args {
            selector: "".into(),
        })
        .is_err()
    );
    assert!(
        analyze(Args {
            selector: "[attr".into(),
        })
        .is_err()
    );
    assert!(
        analyze(Args {
            selector: "@media".into(),
        })
        .is_err()
    );
}

#[test]
fn where_is_also_zero_self_weight() {
    // :where() 特异性恒为 0
    let out = analyze_one(":where(#app) .item");
    assert_eq!(out.specificity, [0, 1, 0]);
}

#[test]
fn dispatches_via_plugin() {
    let tool = CssSelectorInspector::default();
    let out = tool.call("analyze", json!({"selector": "#a.b"})).unwrap();
    assert_eq!(out["specificity"][0], 1);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&CssSelectorInspector::default())
            .unwrap();
    assert_eq!(checked, 1);
}
