use super::*;
use serde_json::json;

#[test]
fn templates_cover_three_hooks() {
    let templates = templates();
    assert!(templates.len() >= 5);
    assert!(templates.iter().any(|t| t.hook == "pre-commit"));
    assert!(templates.iter().any(|t| t.hook == "commit-msg"));
    assert!(templates.iter().any(|t| t.hook == "pre-push"));
    // 每个模板都有 shebang
    assert!(templates.iter().all(|t| t.content.starts_with("#!/bin/sh")));
}

#[test]
fn explain_detects_husky_and_pre_commit() {
    let husky = explain(ExplainArgs {
        content: r#". "$(dirname -- "$0")/_/husky.sh"
lint-staged
echo done
"#
        .into(),
    })
    .unwrap();
    assert_eq!(husky.source, "husky");
    assert!(husky.commands.iter().any(|c| c == "lint-staged"));

    let pre = explain(ExplainArgs {
        content: "#!/bin/sh\n# Started by pre-commit\npre-commit run --all-files\n".into(),
    })
    .unwrap();
    assert_eq!(pre.source, "pre_commit");
    assert!(pre.commands.iter().any(|c| c == "pre-commit"));

    let plain = explain(ExplainArgs {
        content: "#!/bin/sh\ncargo fmt -- --check\necho ok\n".into(),
    })
    .unwrap();
    assert_eq!(plain.source, "plain");
    assert!(plain.commands.contains(&"cargo".to_owned()));
}

#[test]
fn explain_summarizes_behavior_and_risks() {
    let out = explain(ExplainArgs {
        content: "#!/bin/sh\ngit diff --cached --name-only | xargs eslint\neval \"$CONFIG\"\nrm -rf /tmp/build\nexit 1\n"
            .into(),
    })
    .unwrap();
    assert!(out.uses_staged_files);
    assert!(out.notes.contains(&"blocks_commit"));
    assert!(out.notes.contains(&"reads_staged"));
    assert!(out.notes.contains(&"batch_files"));
    assert!(out.risks.contains(&"destructive_command"));
    assert!(out.risks.contains(&"uses_eval"));
}

#[test]
fn explain_skips_comments_and_assignments() {
    let out = explain(ExplainArgs {
        content: "#!/bin/sh\n# a comment\nPATH=/usr/bin\nif true; then\n  echo hi\nfi\necho done\n"
            .into(),
    })
    .unwrap();
    // 只应有 shell 名（if/echo 均被过滤；true 是首词命令）
    assert!(!out.commands.contains(&"echo".to_owned()));
    assert!(!out.commands.iter().any(|c| c.contains('=')));
}

#[test]
fn explain_rejects_empty() {
    assert!(
        explain(ExplainArgs {
            content: "   \n".into(),
        })
        .is_err()
    );
}

#[test]
fn generate_known_and_unknown_templates() {
    let out = generate(GenerateArgs {
        template: "pre_push_large_files".into(),
        max_mb: Some(50),
    })
    .unwrap();
    assert_eq!(out.hook, "pre-push");
    assert_eq!(out.path, ".git/hooks/pre-push");
    assert!(out.content.contains("TF_PUSH_MAX_MB:-50"));

    let out = generate(GenerateArgs {
        template: "commit_msg_convention".into(),
        max_mb: None,
    })
    .unwrap();
    assert_eq!(out.hook, "commit-msg");

    assert!(
        generate(GenerateArgs {
            template: "nope".into(),
            max_mb: None,
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = GitHooksManager::default();
    let out = tool.call("templates", json!({})).unwrap();
    assert!(out.as_array().unwrap().len() >= 5);
    let out = tool
        .call("explain", json!({"content": "#!/bin/sh\ncargo test\n"}))
        .unwrap();
    assert_eq!(out["source"], "plain");
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&GitHooksManager::default()).unwrap();
    assert_eq!(checked, 3);
}
