use super::*;
use serde_json::json;

fn run(source: &str, mode: &str) -> Output {
    process(Args {
        source: source.into(),
        mode: mode.into(),
        indent: None,
        remove_comments: None,
    })
    .unwrap()
}

#[test]
fn minify_strips_comments_and_whitespace() {
    let out = run(
        "// leading\nconst a = 1; /* block */\nconst b = 2;\n",
        "minify",
    );
    assert_eq!(out.output, "const a=1;const b=2;");
    assert!(out.ratio < 100.0);
}

#[test]
fn minify_preserves_strings_and_regex() {
    let out = run(
        "const s = \"hello // world\"; const r = /a\\/b/g; const t = `x ${1 + 2} y`;",
        "minify",
    );
    assert!(out.output.contains("\"hello // world\""));
    assert!(out.output.contains("/a\\/b/g"));
    assert!(out.output.contains("`x ${1 + 2} y`"));
}

#[test]
fn minify_keeps_ambiguous_spaces() {
    let out = run("const sum = a + +b - -c;", "minify");
    assert_eq!(out.output, "const sum=a+ +b- -c;");

    let out = run("return a;", "minify");
    assert_eq!(out.output, "return a;");

    let out = run("let x = 1; let y = x in list;", "minify");
    assert!(out.output.contains("x in list") || out.output.contains("x in list;"));
}

#[test]
fn regex_vs_division_disambiguation() {
    // 除号：前面是标识符
    let out = run("const q = a / b / c;", "minify");
    assert_eq!(out.output, "const q=a/b/c;");
    // 正则：前面是括号
    let out = run("const r = (a) /x/.test(s);", "minify");
    assert!(out.output.contains("/x/.test"));
}

#[test]
fn template_string_nested_braces() {
    let out = run("const s = `a ${ { k: 1 }.k } b`;", "minify");
    assert!(
        out.output.contains("`a ${ { k: 1 }.k } b`")
            || out.output.contains("`a ${{k:1}.k} b`")
            || out.output.contains("`a ${{ k: 1 }.k} b`")
    );
    // 关键是无损：原样保留模板串
    assert!(out.output.contains('`'));
}

#[test]
fn beautify_indents_blocks() {
    let out = run("function f(a,b){if(a){return b}else{return 0}}", "beautify");
    let lines: Vec<&str> = out.output.lines().collect();
    assert!(
        lines.iter().any(|l| l.starts_with("  if")),
        "lines: {lines:?}"
    );
    // 深度检查：return 行有两级缩进
    assert!(out.output.contains("\n    return"));
    // } 收回一级
    assert!(out.output.lines().filter(|l| l.trim() == "}").count() >= 2);
}

#[test]
fn beautify_keeps_comments_by_default() {
    let out = run("// note\nlet x = 1;", "beautify");
    assert!(out.output.contains("// note"));
    let out = process(Args {
        source: "// note\nlet x = 1;".into(),
        mode: "beautify".into(),
        indent: None,
        remove_comments: Some(true),
    })
    .unwrap();
    assert!(!out.output.contains("// note"));
}

#[test]
fn beautify_for_semicolons_stay_inline() {
    let out = run("for(let i=0;i<3;i++){f(i)}", "beautify");
    assert!(
        out.output.contains("for (let i = 0; i < 3; i++) {")
            || out.output.lines().next().unwrap().contains("for")
    );
    assert!(
        !out.output.contains("i++;\n)"),
        "for 分号不应导致括号内换行"
    );
}

#[test]
fn rejects_empty_and_bad_mode() {
    assert!(
        process(Args {
            source: "   ".into(),
            mode: "minify".into(),
            indent: None,
            remove_comments: None,
        })
        .is_err()
    );
    assert!(
        process(Args {
            source: "let x = 1;".into(),
            mode: "obfuscate".into(),
            indent: None,
            remove_comments: None,
        })
        .is_err()
    );
}

#[test]
fn size_stats_reported() {
    let out = run("const x = 1;", "minify");
    assert_eq!(out.original_size, 12);
    assert!(out.new_size < out.original_size);
    assert_eq!(out.mode, "minify");
}

#[test]
fn dispatches_via_plugin() {
    let tool = JsMinifyBeautify::default();
    let out = tool
        .call("process", json!({"source": "let a = 1;", "mode": "minify"}))
        .unwrap();
    assert!(out["newSize"].as_u64().unwrap() < out["originalSize"].as_u64().unwrap());
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&JsMinifyBeautify::default()).unwrap();
    assert_eq!(checked, 1);
}
