use super::*;
use serde_json::json;

#[test]
fn valid_simple_and_select() {
    let out = check(Args {
        message: "Hello {name}".into(),
    })
    .unwrap();
    assert!(out.valid);
    assert_eq!(out.args, vec!["name".to_string()]);
    let out = check(Args {
        message: "{count, select, other {You have {count, number} items}}".into(),
    })
    .unwrap();
    assert!(out.valid, "issues: {:?}", out.issues);
    assert!(out.branches.contains(&"select".to_string()));
}

#[test]
fn plural_with_offset_and_nested_args() {
    let out = check(Args {
        message:
            "{count, plural, offset:1 =0 {None} one {You and # other} other {{count} and # others}}"
                .into(),
    })
    .unwrap();
    assert!(out.valid, "issues: {:?}", out.issues);
    assert!(out.args.contains(&"count".to_string()));
    assert!(out.branches.contains(&"plural_branches".to_string()));
}

#[test]
fn detects_missing_other_and_duplicates() {
    let out = check(Args {
        message: "{n, select, male {He} female {She}}".into(),
    })
    .unwrap();
    assert!(!out.valid);
    assert!(out.issues.iter().any(|i| i.rule == "missing_other"));
    let out = check(Args {
        message: "{n, select, male {A} male {B} other {O}}".into(),
    })
    .unwrap();
    assert!(
        out.issues
            .iter()
            .any(|i| i.rule == "duplicate_branch" && i.detail == "male")
    );
}

#[test]
fn detects_unbalanced_and_quotes() {
    let out = check(Args {
        message: "{name".into(),
    })
    .unwrap();
    assert!(out.issues.iter().any(|i| i.rule == "unbalanced_brace"));
    let out = check(Args {
        message: "it's {name} o''clock".into(),
    })
    .unwrap();
    assert!(
        out.issues.iter().any(|i| i.rule == "unclosed_quote"),
        "issues: {:?}",
        out.issues
    );
}

#[test]
fn reports_unsupported_argument_styles() {
    let out = check(Args {
        message: "{d, date, short}".into(),
    })
    .unwrap();
    assert!(
        out.unsupported_features
            .contains(&"argument_style:date".to_string())
    );
}

#[test]
fn validates_input() {
    let err = check(Args {
        message: "  ".into(),
    })
    .unwrap_err();
    assert_eq!(err.code, "icu.empty_message");
    let err = check(Args {
        message: "x".repeat(MAX_MESSAGE + 1),
    })
    .unwrap_err();
    assert_eq!(err.code, "icu.too_large");
}

#[test]
fn dispatches_via_plugin() {
    let out = IcuLint::default()
        .call("check", json!({"message": "Hello {name}"}))
        .unwrap();
    assert_eq!(out["valid"], true);
    assert_eq!(
        IcuLint::default().call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked = tf_plugin_api::interface::check_declared_interfaces(&IcuLint::default()).unwrap();
    assert_eq!(checked, 2);
}
