//! Git Hooks 管理后端：内置模板（pre-commit/commit-msg/pre-push）、粘贴内容
//! 的来源识别与行为摘要、按模板生成可安装脚本。执行与启停由宿主文件系统
//! 完成，后端只做纯文本处理。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct GitHooksManager {
    manifest: Manifest,
}

impl Default for GitHooksManager {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for GitHooksManager {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "templates" => to_value(templates()),
            "explain" => to_value(explain(parse_args(args)?)?),
            "generate" => to_value(generate(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(GitHooksManager);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    /// 模板 id（locales templates.<id>）
    pub id: &'static str,
    /// 安装到哪个 hook
    pub hook: &'static str,
    /// 脚本正文（POSIX sh）
    pub content: String,
}

pub fn templates() -> Vec<Template> {
    vec![
        Template {
            id: "lint_staged",
            hook: "pre-commit",
            content: r#"#!/bin/sh
# pre-commit: lint and format staged files
staged=$(git diff --cached --name-only --diff-filter=ACM | grep -E '\.(ts|tsx|js|jsx|rs|vue)$')
if [ -z "$staged" ]; then
  exit 0
fi
# eslint
if command -v pnpm >/dev/null 2>&1; then
  echo "$staged" | grep -E '\.(ts|tsx|js|jsx|vue)$' | xargs pnpm exec eslint --max-warnings 0 || exit 1
fi
# rustfmt
if command -v cargo >/dev/null 2>&1; then
  echo "$staged" | grep -E '\.rs$' | xargs -r cargo fmt -- --check || exit 1
fi
exit 0
"#
            .to_owned(),
        },
        Template {
            id: "commit_msg_convention",
            hook: "commit-msg",
            content: r#"#!/bin/sh
# commit-msg: enforce Conventional Commits (type(scope): subject)
msg_file="$1"
subject=$(head -n 1 "$msg_file")
pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test|i18n)(\([a-z0-9-]+\))?!?: .{1,72}$'
if ! echo "$subject" | grep -Eq "$pattern"; then
  echo "commit subject must match Conventional Commits: type(scope): subject (<=72 chars)"
  exit 1
fi
exit 0
"#
            .to_owned(),
        },
        Template {
            id: "pre_push_large_files",
            hook: "pre-push",
            content: r#"#!/bin/sh
# pre-push: reject files larger than the limit (default 10 MiB)
LIMIT_MB=${TF_PUSH_MAX_MB:-10}
zero="0000000000000000000000000000000000000000"
while read local_ref local_sha remote_ref remote_sha; do
  [ "$local_sha" = "$zero" ] && continue
  for file in $(git diff --name-only "$remote_sha" "$local_sha" 2>/dev/null); do
    size=$(git cat-file -s "$local_sha:$file" 2>/dev/null) || continue
    if [ "$size" -gt $((LIMIT_MB * 1024 * 1024)) ]; then
      echo "push rejected: $file is ${size} bytes (limit ${LIMIT_MB} MiB)"
      exit 1
    fi
  done
done
exit 0
"#
            .to_owned(),
        },
        Template {
            id: "no_secrets",
            hook: "pre-commit",
            content: r#"#!/bin/sh
# pre-commit: block staged files that look like secrets
staged=$(git diff --cached --name-only --diff-filter=ACM)
if [ -z "$staged" ]; then
  exit 0
fi
# 常见密钥形态：赋值长 token、私钥块
if git diff --cached -U0 | grep -iE '^\+.*(api[_-]?key|secret|token)\s*[:=]\s*["'"'"']?[A-Za-z0-9+/_-]{24,}'; then
  echo "possible secret found; remove it or use env vars"
  exit 1
fi
if git diff --cached --name-only | grep -qE 'id_rsa|\.pem$'; then
  echo "private key file staged"
  exit 1
fi
exit 0
"#
            .to_owned(),
        },
        Template {
            id: "cargo_test",
            hook: "pre-push",
            content: r#"#!/bin/sh
# pre-push: run the test suite before pushing
if command -v cargo >/dev/null 2>&1 && [ -f Cargo.toml ]; then
  cargo test --quiet || exit 1
fi
if [ -f package.json ] && command -v pnpm >/dev/null 2>&1; then
  pnpm test || exit 1
fi
exit 0
"#
            .to_owned(),
        },
    ]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainArgs {
    /// hook 脚本内容
    pub content: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainOutput {
    /// husky / pre_commit / plain / unknown
    pub source: &'static str,
    /// 提取到的命令（去重，按出现顺序）
    pub commands: Vec<String>,
    /// 行为要点（notes.<key>）
    pub notes: Vec<&'static str>,
    /// 风险键（risk.<key>）
    pub risks: Vec<&'static str>,
    /// 是否读取暂存区（pre-commit 典型行为）
    pub uses_staged_files: bool,
}

/// 来源识别标志
const HUSKY_MARKERS: [&str; 3] = [".husky/_", "husky.sh", "husky.sh;"];
const PRE_COMMIT_MARKERS: [&str; 2] = ["Started by pre-commit", "pre-commit.com"];

pub fn explain(args: ExplainArgs) -> PluginResult<ExplainOutput> {
    let content = args.content;
    if content.trim().is_empty() {
        return Err(PluginError::new("hooks.empty_content"));
    }
    if content.len() > 256 * 1024 {
        return Err(PluginError::new("hooks.too_large").with("max", 256 * 1024));
    }
    let source = if HUSKY_MARKERS.iter().any(|m| content.contains(m)) {
        "husky"
    } else if PRE_COMMIT_MARKERS.iter().any(|m| content.contains(m)) {
        "pre_commit"
    } else if content.contains("#!/bin/sh") || content.contains("#!/bin/bash") {
        "plain"
    } else {
        "unknown"
    };
    // 提取命令行首词：跳过注释、变量赋值与保留字
    const RESERVED: [&str; 8] = ["if", "then", "else", "fi", "for", "do", "done", "while"];
    let mut commands: Vec<String> = Vec::new();
    let mut uses_staged = false;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.contains("git diff --cached") || line.contains("git diff --staged") {
            uses_staged = true;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        let command = first
            .split('/')
            .next_back()
            .unwrap_or(first)
            .trim_end_matches(':');
        if command.is_empty()
            || RESERVED.contains(&command)
            || command == "echo"
            || command.starts_with('$')
            || command.starts_with('#')
            || command.contains('=')
        {
            continue;
        }
        if !commands.iter().any(|c| c == command) {
            commands.push(command.to_owned());
        }
        if commands.len() >= 20 {
            break;
        }
    }
    let mut notes = Vec::new();
    if content.contains("exit 1") || content.contains("exit $") {
        notes.push("blocks_commit");
    }
    if content.contains("git diff --cached") || content.contains("git diff --staged") {
        notes.push("reads_staged");
    }
    if content.contains("cargo ") || content.contains("pnpm ") || content.contains("npm ") {
        notes.push("runs_build_tool");
    }
    if content.contains("xargs") {
        notes.push("batch_files");
    }
    let mut risks = Vec::new();
    if content.contains("rm -rf") {
        risks.push("destructive_command");
    }
    if content.contains("curl ") && content.contains("| sh") {
        risks.push("remote_script");
    }
    if content.contains("eval ") {
        risks.push("uses_eval");
    }
    if content.contains("--force") {
        risks.push("force_flag");
    }
    Ok(ExplainOutput {
        source,
        commands,
        notes,
        risks,
        uses_staged_files: uses_staged,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateArgs {
    /// 模板 id（templates 返回列表中的 id）
    pub template: String,
    /// pre-push 大文件上限（MiB，仅 pre_push_large_files 使用）
    #[serde(default)]
    pub max_mb: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateOutput {
    pub hook: &'static str,
    /// 建议安装路径（.git/hooks/<hook> 或 core.hooksPath）
    pub path: String,
    pub content: String,
}

pub fn generate(args: GenerateArgs) -> PluginResult<GenerateOutput> {
    let template = templates()
        .into_iter()
        .find(|t| t.id == args.template)
        .ok_or_else(|| {
            PluginError::new("hooks.unknown_template").with("template", args.template.clone())
        })?;
    let mut content = template.content;
    if let Some(max) = args.max_mb {
        content = content.replace("TF_PUSH_MAX_MB:-10", &format!("TF_PUSH_MAX_MB:-{max}"));
    }
    Ok(GenerateOutput {
        hook: template.hook,
        path: format!(".git/hooks/{}", template.hook),
        content,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
