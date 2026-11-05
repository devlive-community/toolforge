use super::*;

fn call(function: &str, args: Value) -> Value {
    RandomTool::default().call(function, args).unwrap()
}

#[test]
fn every_operation_reports_seed_usage() {
    let n = call(
        "numbers",
        json!({ "min": 1, "max": 10, "count": 3, "seed": "x" }),
    );
    assert_eq!(n["seeded"], true);
    assert_eq!(n["algorithm"], "toolforge-random-v1");
    assert_eq!(
        n,
        call(
            "numbers",
            json!({ "min": 1, "max": 10, "count": 3, "seed": "x" })
        )
    );
    let d = call(
        "draw",
        json!({ "items": "Ann\nBob*2", "weighted": true, "count": 2 }),
    );
    assert_eq!(
        (d["seeded"].as_bool(), d["total"].as_u64()),
        (Some(false), Some(2))
    );
    let s = call("shuffle", json!({ "items": "a\nb\nc" }));
    assert_eq!(s["items"].as_array().unwrap().len(), 3);
    let g = call("groups", json!({ "items": "a\nb\nc\nd", "groups": 2 }));
    assert_eq!(g["groups"].as_array().unwrap().len(), 2);
    let r = call("dice", json!({ "count": 3, "sides": 6, "seed": "x" }));
    let sum: u64 = r["rolls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .sum();
    assert_eq!(r["sum"].as_u64(), Some(sum));
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&RandomTool::default()).unwrap();
    assert_eq!(checked, 6);
}

#[test]
fn wheel_excludes_previous_winners_and_draws() {
    let tool = RandomTool::default();
    let out = tool
        .call(
            "wheel",
            json!({"items": "张三\n李四\n王五\n赵六", "count": 2, "prize": "一等奖"}),
        )
        .unwrap();
    let winners: Vec<&str> = out["winners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    assert_eq!(winners.len(), 2);
    assert_eq!(out["prize"], "一等奖");
    assert_eq!(out["total"], 4);
    assert!(out["svg"].as_str().unwrap().starts_with("<svg"));

    // 第二轮剔除已中奖者
    let out = tool
        .call(
            "wheel",
            json!({"items": "张三\n李四\n王五\n赵六", "count": 1, "exclude": winners}),
        )
        .unwrap();
    let winners2: Vec<&str> = out["winners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    for previous in &winners {
        assert!(!winners2.contains(previous));
    }
    assert_eq!(out["total"], 4 - winners.len() as u64);

    // 全部抽完后不足额报错
    assert!(tool
        .call(
            "wheel",
            json!({"items": "张三\n李四\n王五\n赵六", "count": 3, "exclude": [winners[0], winners2[0]]})
        )
        .is_err());
}
