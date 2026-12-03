use super::*;

fn decode(html: &str) -> String {
    let start = html.find("base64,").unwrap() + 7;
    let data = &html[start..html[start..].find('"').unwrap() + start];
    let mut bytes = Vec::new();
    let value = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            _ => 63,
        }
    };
    for chunk in data.as_bytes().chunks(4) {
        let n = chunk
            .iter()
            .filter(|c| **c != b'=')
            .enumerate()
            .fold(0u32, |n, (i, c)| n | value(*c) << (18 - 6 * i));
        let len = chunk.iter().filter(|c| **c != b'=').count() - 1;
        bytes.extend((0..len).map(|i| (n >> (16 - 8 * i)) as u8));
    }
    String::from_utf8(bytes).unwrap()
}

#[test]
fn base64_matches_known_vectors() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
}

#[test]
fn flowchart_becomes_an_svg_image() {
    let html = to_html(
        "flowchart LR\n  A[开始] --> B{判断}\n  B -->|是| C[结束]",
        "diagram",
    );
    assert!(html.starts_with(
        "<figure class=\"mermaid\"><img alt=\"diagram\" src=\"data:image/svg+xml;base64,"
    ));
    let svg = decode(&html);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("开始"));
}

#[test]
fn several_diagram_types_render() {
    for source in [
        "sequenceDiagram\n  Alice->>Bob: Hi\n  Bob-->>Alice: Hello",
        "classDiagram\n  Animal <|-- Duck",
        "stateDiagram-v2\n  [*] --> Still\n  Still --> [*]",
        "erDiagram\n  CUSTOMER ||--o{ ORDER : places",
        "pie title Pets\n  \"Dogs\" : 386\n  \"Cats\" : 85",
        "gantt\n  title Plan\n  dateFormat YYYY-MM-DD\n  section A\n  Task :a1, 2024-01-01, 3d",
    ] {
        let html = to_html(source, "diagram");
        assert!(html.contains("<img"), "{source}: {html}");
    }
}

#[test]
fn errors_show_message_and_escaped_source() {
    let html = to_html("flowchart LR\n  A --> <img src=x onerror=1>[", "diagram");
    if html.contains("mermaid-error") {
        assert!(!html.contains("<img src=x"));
        assert!(html.contains("&lt;img"));
    } else {
        // 渲染器接受了这段输入：内容只在图片内部，不会进入页面
        assert!(!html.contains("onerror=1>"));
    }
    let garbage = to_html("not a diagram at all", "diagram");
    assert!(garbage.contains("mermaid-error"), "{garbage}");
}

#[test]
fn oversized_diagrams_are_refused() {
    let html = to_html(
        &format!("flowchart LR\n{}", "A-->B\n".repeat(20_000)),
        "diagram",
    );
    assert!(html.contains("mermaid-error"));
}

#[test]
fn malformed_inputs_do_not_panic() {
    for source in [
        "",
        "flowchart",
        "flowchart LR\n  A -->",
        "sequenceDiagram\n  ->>",
        "pie\n  \"x\" : -1",
        "graph TD\n  A((((",
        "gantt\n  dateFormat\n  x :",
        "classDiagram\n  class {",
        "stateDiagram-v2\n  state {\n",
        "erDiagram\n  A ||--",
        "flowchart LR\n  subgraph\n  end\n  end",
    ] {
        let _ = to_html(source, "diagram");
    }
}
