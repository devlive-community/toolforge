use super::*;
use serde_json::json;

#[test]
fn parses_standard_plate() {
    let out = parse(Args {
        plate: "京A·12345".into(),
    })
    .unwrap();
    assert!(out.valid);
    assert_eq!(out.normalized, "京A12345");
    assert_eq!(out.province, Some("北京"));
    assert_eq!(out.office, Some('A'));
    assert_eq!(out.kind, "standard");
    assert_eq!(out.energy, "none");
}

#[test]
fn parses_nev_plate() {
    let out = parse(Args {
        plate: "沪AD12345".into(),
    })
    .unwrap();
    assert!(out.valid);
    assert_eq!(out.kind, "nev");
    assert_eq!(out.energy, "electric");
    let out = parse(Args {
        plate: "沪AF12345".into(),
    })
    .unwrap();
    assert_eq!(out.energy, "hybrid");
}

#[test]
fn lowercase_and_separators_are_normalized() {
    let out = parse(Args {
        plate: "粤b.d1234".into(),
    })
    .unwrap();
    assert_eq!(out.normalized, "粤BD1234");
    assert!(out.valid);
}

#[test]
fn reports_provinces_issues_and_forbidden_letters() {
    let out = parse(Args {
        plate: "Z A12345".into(),
    })
    .unwrap();
    assert!(!out.valid);
    assert!(out.issues.contains(&"province".to_string()));
    let out = parse(Args {
        plate: "京AI1234".into(),
    })
    .unwrap();
    assert!(!out.valid, "I is forbidden");
    assert!(out.issues.contains(&"charset".to_string()));
    let out = parse(Args {
        plate: "京A12".into(),
    })
    .unwrap();
    assert!(out.issues.contains(&"format".to_string()));
}

#[test]
fn rejects_empty() {
    let err = parse(Args { plate: "  ".into() }).unwrap_err();
    assert_eq!(err.code, "plate.empty");
}

#[test]
fn dispatches_via_plugin() {
    let out = LicensePlate::default()
        .call("parse", json!({"plate": "京A12345"}))
        .unwrap();
    assert_eq!(out["valid"], true);
    assert_eq!(
        LicensePlate::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&LicensePlate::default()).unwrap();
    assert_eq!(checked, 1);
}
