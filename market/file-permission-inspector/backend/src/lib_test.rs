use super::*;
use serde_json::json;

fn conv(input: &str) -> Output {
    convert(Args {
        input: input.into(),
    })
    .unwrap()
}

#[test]
fn octal_to_symbolic() {
    let out = conv("644");
    assert_eq!(out.octal, "0644");
    assert_eq!(out.symbolic, "rw-r--r--");
    assert!(out.owner.read && out.owner.write && !out.owner.execute);
    assert!(!out.other.write);
    assert!(out.risks.is_empty());
    assert_eq!(out.suggestion, "0644");

    let out = conv("755");
    assert_eq!(out.symbolic, "rwxr-xr-x");
    assert_eq!(out.suggestion, "0755");
}

#[test]
fn special_bits_render_as_sticky_letters() {
    let out = conv("4755");
    assert_eq!(out.symbolic, "rwsr-xr-x");
    assert!(out.special.setuid);
    assert!(out.risks.contains(&"setuid"));

    let out = conv("2750");
    assert_eq!(out.symbolic, "rwxr-s---");
    assert!(out.special.setgid);

    let out = conv("1777");
    assert_eq!(out.symbolic, "rwxrwxrwt");
    assert!(out.risks.contains(&"world_writable"));

    // 特殊位存在但执行位缺失：大写字母
    let out = conv("4644");
    assert_eq!(out.symbolic, "rwSr--r--");
}

#[test]
fn symbolic_to_octal() {
    let out = conv("u=rwx,g=rx,o=r");
    assert_eq!(out.octal, "0754");
    assert_eq!(out.symbolic_full, "u=rwx,g=rx,o=r");

    let out = conv("u=rw,g=r,o=r");
    assert_eq!(out.octal, "0644");

    // 省略 who 视为 a
    let out = conv("+x");
    assert_eq!(out.octal, "0111");

    let out = conv("a+x");
    assert_eq!(out.octal, "0111");

    let out = conv("go-w");
    assert_eq!(out.octal, "0000");

    let out = conv("u+s");
    assert_eq!(out.octal, "4000");

    let out = conv("o+t");
    assert_eq!(out.octal, "1000");
}

#[test]
fn symbolic_clauses_chain() {
    // 基于 0 逐子句叠加：u=rw + g=r + o-r 无操作
    let out = conv("u=rw,g=r,o-r");
    assert_eq!(out.octal, "0640");
}

#[test]
fn rejects_bad_input() {
    assert!(convert(Args { input: "".into() }).is_err());
    // 八进制越界数字
    assert!(
        convert(Args {
            input: "648".into(),
        })
        .is_err()
    );
    // 长度不符
    assert!(convert(Args { input: "75".into() }).is_err());
    // 非法符号
    assert!(
        convert(Args {
            input: "u=q".into(),
        })
        .is_err()
    );
    assert!(
        convert(Args {
            input: "x=rw".into(),
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = FilePermissionInspector::default();
    let out = tool.call("convert", json!({"input": "640"})).unwrap();
    assert_eq!(out["symbolic"], "rw-r-----");
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&FilePermissionInspector::default())
            .unwrap();
    assert_eq!(checked, 1);
}
