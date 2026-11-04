use super::*;
use serde_json::json;

fn chat_args(messages: Vec<String>) -> Args {
    Args {
        mode: "chat".into(),
        style: None,
        title: Some("测试群".into()),
        messages,
        watermark: None,
        text_color: None,
    }
}

#[test]
fn chat_renders_bubbles_and_header() {
    let out = render(chat_args(vec![
        "l|text|你好，这是一条测试消息".into(),
        "c|time|12:30".into(),
        "r|text|收到".into(),
        "l|image|截图".into(),
    ]))
    .unwrap();
    assert_eq!(out.rendered, 4);
    assert!(out.svg.contains("测试群"));
    assert!(out.svg.contains("你好，这是一条测试消息"));
    assert!(out.svg.contains("12:30"));
    assert!(out.svg.contains(WATERMARK_TEXT));
    // 左右气泡位置：右侧气泡 x 大于左侧
    assert!(out.svg.contains("fill='#95ec69'"), "green bubble");
    assert_eq!(out.width, 500);
    assert!(out.height > 100);
}

#[test]
fn watermark_can_be_disabled() {
    let mut args = chat_args(vec!["r|text|hi".into()]);
    args.watermark = Some(false);
    let out = render(args).unwrap();
    assert!(!out.svg.contains(WATERMARK_TEXT));
}

#[test]
fn dark_style_uses_dark_palette() {
    let mut args = chat_args(vec!["l|text|消息".into()]);
    args.style = Some("dark".into());
    let out = render(args).unwrap();
    assert!(out.svg.contains("#111318"));
}

#[test]
fn long_text_wraps_into_bubble() {
    let long = "很长的消息".repeat(20);
    let out = render(chat_args(vec![format!("l|text|{long}")])).unwrap();
    // 折行产生多个 <text>
    let text_count = out.svg.matches("<text").count();
    assert!(text_count > 3, "expected wrapped lines, got {text_count}");
}

#[test]
fn danmaku_renders_lanes() {
    let args = Args {
        mode: "danmaku".into(),
        style: None,
        title: None,
        messages: vec![
            "c|dm|前排围观".into(),
            "c|dm|哈哈哈哈".into(),
            "c|dm|太精彩了".into(),
        ],
        watermark: None,
        text_color: Some("#ffd700".into()),
    };
    let out = render(args).unwrap();
    assert_eq!(out.rendered, 3);
    assert!(out.svg.contains("前排围观"));
    assert!(out.svg.contains("#ffd700"));
    assert_eq!(out.width, 960);
}

#[test]
fn rejects_bad_inputs() {
    assert!(render(chat_args(vec![])).is_err(), "empty messages");
    assert!(
        render(chat_args(vec!["x|text|hi".into()])).is_err(),
        "bad side"
    );
    assert!(
        render(chat_args(vec!["l|audio|hi".into()])).is_err(),
        "bad kind"
    );
    assert!(
        render(chat_args(vec!["l|text|".into()])).is_err(),
        "empty text"
    );
    assert!(
        render(chat_args(vec![format!("l|text|{}", "长".repeat(600))])).is_err(),
        "too long"
    );
    // bad mode
    let mut args = chat_args(vec!["l|text|hi".into()]);
    args.mode = "other".into();
    assert!(render(args).is_err());
}

#[test]
fn messages_over_limit_rejected() {
    let messages: Vec<String> = (0..101).map(|i| format!("l|text|消息{i}")).collect();
    assert!(render(chat_args(messages)).is_err());
}

#[test]
fn dispatches_via_plugin() {
    let tool = ChatMockup::default();
    let out = tool
        .call(
            "render",
            json!({"mode": "chat", "messages": ["l|text|你好"]}),
        )
        .unwrap();
    assert!(out["svg"].as_str().unwrap().starts_with("<svg"));
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&ChatMockup::default()).unwrap();
    assert_eq!(checked, 1);
}
