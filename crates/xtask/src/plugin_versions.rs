//! 已发布在线插件的版本检查：插件的输入（插件目录、插件 SDK、实际编译进 WASM 的依赖）
//! 相对基准有变化，而当前 version 已经在 `plugins` 预发布中发布过，就必须递增 version。
//!
//! PR CI（基准为 merge-base）、发布流程 plugins.yml（基准为上次发布的提交）和作者本地
//! 共用这一实现，规则完全一致；`--fix` 会把需要递增的插件一次性递增好。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;
use serde_json::Value;

use crate::notes::git;
use crate::plugin::{cargo, crate_name};

/// 本地运行且没有 GITHUB_REPOSITORY 时读取的仓库
const REPOSITORY: &str = "devlive-community/toolforge";
const RELEASE_TAG: &str = "plugins";
/// 插件 SDK：改动默认算作所有已发布插件的输入
pub const SDK_PATHS: &[&str] = &[
    "packages/plugin-ui-sdk",
    "packages/plugin-build",
    "crates/tf-plugin-api",
    "crates/tf-plugin-guest",
    "wit",
];
/// 只随发布递增版本号的 SDK 清单：不按路径比较，依赖改动由 cargo tree 比较发现
const SDK_MANIFESTS: &[&str] = &[
    "crates/tf-plugin-api/Cargo.toml",
    "crates/tf-plugin-guest/Cargo.toml",
];
/// 这些文件有改动时才逐个比较插件实际编译的依赖
const CARGO_INPUTS: &[&str] = &[
    "Cargo.lock",
    "Cargo.toml",
    "crates/tf-plugin-api/Cargo.toml",
    "crates/tf-plugin-guest/Cargo.toml",
];
/// 只影响宿主的 SDK 提交清单
const HOST_ONLY: &str = ".github/plugin-sdk-host-only.txt";
/// 版本号每段最大值，超过就进位（与 scripts/release.sh 的 VERSION_PART_MAX 一致）
const VERSION_PART_MAX: u64 = 10;

pub struct Options {
    /// 基准提交；缺省为上次成功发布（Plugins 工作流）的提交
    pub base: Option<String>,
    /// 已发布资产：release JSON 文件或 .tfp 所在目录；缺省从 GitHub 读取
    pub published: Vec<PathBuf>,
    /// 写出尚未发布、需要打包的插件 slug
    pub pending: Option<PathBuf>,
    /// 直接递增需要递增的插件
    pub fix: bool,
}

/// 输入变了却没有递增版本的已发布插件
#[derive(Debug, PartialEq)]
pub struct Stale {
    pub slug: String,
    pub version: String,
    pub next: String,
    pub reasons: Vec<String>,
}

pub fn run(root: &Path, options: &Options) -> Result<(), String> {
    let repository = std::env::var("GITHUB_REPOSITORY").unwrap_or_else(|_| REPOSITORY.to_owned());
    let published = if options.published.is_empty() {
        fetch_published(root, &repository)?
    } else {
        let mut names = BTreeSet::new();
        for source in &options.published {
            names.extend(load_published(source)?);
        }
        names
    };
    let base = match &options.base {
        Some(base) => base.clone(),
        None => last_publication(root, &repository)?,
    };
    let base = git(
        root,
        &["rev-parse", "--verify", &format!("{base}^{{commit}}")],
    )
    .map_err(|_| {
        format!(
            "base commit {base} is not in this clone; fetch it first: \
                 git fetch https://github.com/{repository}.git dev"
        )
    })?;
    println!("  base {base}, {} published packages", published.len());

    let mut pending = Vec::new();
    let mut stale = Vec::new();
    let changes = Changes::read(root, &base)?;
    let mut base_checkout: Option<BaseCheckout> = None;
    for (slug, manifest) in plugins(root)? {
        let id = string_field(&manifest, "id", &slug)?;
        let version = string_field(&manifest, "version", &slug)?;
        if !published.contains(&package_name(&id, &version)) {
            pending.push(slug);
            continue;
        }
        let mut reasons: Vec<String> = changes
            .inputs(&slug)
            .into_iter()
            .map(|path| format!("changed {path}"))
            .collect();
        if reasons.is_empty() && changes.cargo {
            if base_checkout.is_none() {
                base_checkout = Some(BaseCheckout::create(root, &base)?);
            }
            let checkout = base_checkout.as_ref().map(|c| c.path.as_path());
            let before = checkout.map_or(Ok(None), |c| build_inputs(c, &slug))?;
            let after = build_inputs(root, &slug)?.unwrap_or_default();
            match before {
                None => reasons.push("backend did not exist at the base commit".to_owned()),
                Some(before) => reasons.extend(dependency_changes(&before, &after)),
            }
        }
        if !reasons.is_empty() {
            let next = next_version(&id, &version, &published)?;
            stale.push(Stale {
                slug,
                version,
                next,
                reasons,
            });
        }
    }
    drop(base_checkout);

    if options.fix {
        for item in &stale {
            bump(root, item)?;
            pending.push(item.slug.clone());
        }
        pending.sort();
    }
    if let Some(path) = &options.pending {
        for slug in &pending {
            if !safe_slug(slug) {
                return Err(format!("unsafe plugin slug: {slug}"));
            }
        }
        std::fs::write(
            path,
            pending.iter().map(|s| format!("{s}\n")).collect::<String>(),
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if stale.is_empty() {
        println!("  every published plugin with changed inputs has a new version");
        return Ok(());
    }
    if options.fix {
        for item in &stale {
            println!(
                "  bumped market/{} {} -> {}",
                item.slug, item.version, item.next
            );
        }
        println!(
            "\n  Updated plugins must declare minAppVersion and their function interfaces: \
             run `cargo xtask check rules`."
        );
        return Ok(());
    }
    Err(report(&stale, &base))
}

/// 失败说明：逐个列出插件、建议版本和变化，并给出两种修复方式
pub fn report(stale: &[Stale], base: &str) -> String {
    let annotate = std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true");
    let mut out = format!(
        "{} published plugin(s) changed without a version bump \
         (published plugin inputs changed without a version bump):\n",
        stale.len()
    );
    for item in stale {
        if annotate {
            println!(
                "::error file=market/{}/manifest.json,title=Plugin version not bumped::\
                 {} is already published and its inputs changed; bump version to {}",
                item.slug, item.version, item.next
            );
        }
        out.push_str(&format!(
            "\n  market/{}  {} -> {}\n",
            item.slug, item.version, item.next
        ));
        for reason in &item.reasons {
            out.push_str(&format!("    {reason}\n"));
        }
    }
    out.push_str(&format!(
        "\nFix either way, then run `cargo xtask check rules`:\n\
         \x20 - bump \"version\" in each manifest.json listed above, or\n\
         \x20 - run: cargo xtask plugin versions --base {base} --fix\n\
         SDK changes that only affect the host can be listed in {HOST_ONLY} instead.\n"
    ));
    out
}

/// 基准与当前工作区之间的改动
struct Changes {
    /// market/ 与 SDK 下改动的文件（含未跟踪文件）
    paths: Vec<String>,
    /// SDK 改动全部登记为只影响宿主
    sdk_host_only: bool,
    /// Cargo 依赖相关文件有改动
    cargo: bool,
}

impl Changes {
    fn read(root: &Path, base: &str) -> Result<Self, String> {
        let mut watched = vec!["market"];
        watched.extend(SDK_PATHS);
        let mut paths = changed_paths(root, base, &watched)?;
        paths.sort();
        paths.dedup();

        let mut log = vec!["log", "--format=%H"];
        let range = format!("{base}..HEAD");
        log.push(&range);
        log.push("--");
        log.extend(SDK_PATHS);
        let commits: Vec<String> = git(root, &log)?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        // 未提交的 SDK 改动没有提交 SHA，不可能登记为只影响宿主
        let uncommitted = !changed_paths(root, "HEAD", SDK_PATHS)?.is_empty();
        let acknowledged = match std::fs::read_to_string(root.join(HOST_ONLY)) {
            Ok(text) => parse_host_only(&text)?,
            Err(_) => BTreeSet::new(),
        };
        let sdk_host_only =
            !commits.is_empty() && !uncommitted && commits.iter().all(|c| acknowledged.contains(c));
        if sdk_host_only {
            println!(
                "  SDK changes since the base are host-only: {} commit(s)",
                commits.len()
            );
        }
        let cargo = !changed_paths(root, base, CARGO_INPUTS)?.is_empty();
        Ok(Self {
            paths,
            sdk_host_only,
            cargo,
        })
    }

    /// 某个插件的输入中改动的文件
    fn inputs(&self, slug: &str) -> Vec<String> {
        let own = format!("market/{slug}/");
        self.paths
            .iter()
            .filter(|path| {
                path.starts_with(&own)
                    || (!self.sdk_host_only
                        && !SDK_MANIFESTS.contains(&path.as_str())
                        && SDK_PATHS
                            .iter()
                            .any(|sdk| path.starts_with(&format!("{sdk}/"))))
            })
            .cloned()
            .collect()
    }
}

/// `from` 与工作区相比改动过的文件，包含尚未跟踪的新文件
fn changed_paths(root: &Path, from: &str, paths: &[&str]) -> Result<Vec<String>, String> {
    let mut diff = vec!["diff", "--name-only", from, "--"];
    diff.extend(paths);
    let mut untracked = vec!["ls-files", "--others", "--exclude-standard", "--"];
    untracked.extend(paths);
    let mut result: Vec<String> = git(root, &diff)?.lines().map(str::to_owned).collect();
    result.extend(git(root, &untracked)?.lines().map(str::to_owned));
    result.retain(|line| !line.is_empty());
    Ok(result)
}

/// 基准提交的临时工作区，用完即删
struct BaseCheckout {
    root: PathBuf,
    path: PathBuf,
}

impl BaseCheckout {
    fn create(root: &Path, base: &str) -> Result<Self, String> {
        let parent = std::env::var_os("RUNNER_TEMP").map_or_else(std::env::temp_dir, PathBuf::from);
        let path = parent.join(format!("toolforge-plugin-base-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let _ = git(root, &["worktree", "prune"]);
        let target = path.to_string_lossy().into_owned();
        git(
            root,
            &["worktree", "add", "--force", "--detach", &target, base],
        )?;
        Ok(Self {
            root: root.to_path_buf(),
            path,
        })
    }
}

impl Drop for BaseCheckout {
    fn drop(&mut self) {
        let target = self.path.to_string_lossy().into_owned();
        let _ = git(&self.root, &["worktree", "remove", "--force", &target]);
    }
}

/// 插件实际编译的包与特性：与 `xtask plugin pack` 相同，单独构建这个后端，
/// 特性只在它自己的依赖图里合并；工作区级 Cargo.lock 会合并所有成员，不能直接比较
fn build_inputs(checkout: &Path, slug: &str) -> Result<Option<BTreeSet<String>>, String> {
    let backend = checkout.join("market").join(slug).join("backend");
    if !backend.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let name = crate_name(&backend)?;
    let output = cargo()
        .current_dir(checkout)
        .args([
            "tree",
            "--locked",
            "-q",
            "-p",
            &name,
            "--target",
            "wasm32-wasip2",
            "-e",
            "normal,build",
            "--prefix",
            "none",
            "-f",
            "{p}|{f}",
        ])
        .output()
        .map_err(|e| format!("failed to run cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree for {slug} failed in {}: {}",
            checkout.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(Some(parse_tree(&String::from_utf8_lossy(&output.stdout))))
}

/// 解析 `cargo tree --prefix none -f '{p}|{f}'` 的输出
pub fn parse_tree(output: &str) -> BTreeSet<String> {
    output
        .lines()
        .map(|line| line.trim().trim_end_matches(" (*)"))
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (package, features) = line.rsplit_once('|').unwrap_or((line, ""));
            format!("{} [{features}]", normalize_package(package))
        })
        .collect()
}

/// 本地 path crate 只保留名字：它的版本号是发布元数据、路径随检出位置变化，都不改变编译出的字节；
/// 注册表与 git 依赖保留版本和来源，任何发布都是真实的输入变化
pub fn normalize_package(package: &str) -> String {
    let (package, proc_macro) = match package.strip_suffix(" (proc-macro)") {
        Some(rest) => (rest, " (proc-macro)"),
        None => (package, ""),
    };
    if let Some((head, source)) = package.split_once(" (") {
        let source = source.trim_end_matches(')');
        if !source.contains("://") && !source.starts_with("registry ") {
            let name = head.split(' ').next().unwrap_or(head);
            return format!("{name} (local){proc_macro}");
        }
    }
    format!("{package}{proc_macro}")
}

/// 依赖差异，供失败说明使用
pub fn dependency_changes(before: &BTreeSet<String>, after: &BTreeSet<String>) -> Vec<String> {
    let removed = before
        .difference(after)
        .map(|p| format!("dependency - {p}"));
    let added = after
        .difference(before)
        .map(|p| format!("dependency + {p}"));
    removed.chain(added).collect()
}

/// 解析只影响宿主的 SDK 提交清单：每行「完整 SHA 空格 说明」，# 开头为注释
pub fn parse_host_only(text: &str) -> Result<BTreeSet<String>, String> {
    let sha = Regex::new("^[a-f0-9]{40}$").expect("valid regex");
    let mut commits = BTreeSet::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let commit = line.split_whitespace().next().unwrap_or_default();
        if !sha.is_match(commit) {
            return Err(format!("invalid commit in {HOST_ONLY}: {commit}"));
        }
        commits.insert(commit.to_owned());
    }
    Ok(commits)
}

/// 下一个未发布过的版本：patch 递增，每段超过 VERSION_PART_MAX 时进位
pub fn next_version(
    id: &str,
    version: &str,
    published: &BTreeSet<String>,
) -> Result<String, String> {
    let parts: Vec<u64> = version
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()
        .filter(|p: &Vec<u64>| p.len() == 3)
        .ok_or_else(|| format!("{id}: version {version} is not x.y.z"))?;
    let (mut major, mut minor, mut patch) = (parts[0], parts[1], parts[2]);
    loop {
        patch += 1;
        if patch > VERSION_PART_MAX {
            patch = 0;
            minor += 1;
            if minor > VERSION_PART_MAX {
                minor = 0;
                major += 1;
            }
        }
        let next = format!("{major}.{minor}.{patch}");
        if !published.contains(&package_name(id, &next)) {
            return Ok(next);
        }
    }
}

/// 只替换顶层 version 字段，保留 manifest 其余内容和格式
pub fn set_version(text: &str, from: &str, to: &str) -> Result<String, String> {
    let pattern = Regex::new(&format!(r#""version"(\s*):(\s*)"{}""#, regex::escape(from)))
        .expect("valid regex");
    let updated = pattern
        .replacen(text, 1, format!(r#""version"${{1}}:${{2}}"{to}""#))
        .into_owned();
    let mut expected: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    expected["version"] = Value::String(to.to_owned());
    let actual: Value = serde_json::from_str(&updated).map_err(|e| e.to_string())?;
    if actual != expected {
        return Err(format!("cannot rewrite version {from} -> {to} in place"));
    }
    Ok(updated)
}

fn bump(root: &Path, item: &Stale) -> Result<(), String> {
    let path = root.join("market").join(&item.slug).join("manifest.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let updated = set_version(&text, &item.version, &item.next)
        .map_err(|e| format!("market/{}/manifest.json: {e}", item.slug))?;
    std::fs::write(&path, updated).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn package_name(id: &str, version: &str) -> String {
    format!("{id}-{version}.tfp")
}

pub fn safe_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// market/ 下的全部在线插件，按 slug 排序
fn plugins(root: &Path) -> Result<Vec<(String, Value)>, String> {
    let dir = root.join("market");
    let mut result = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let manifest = entry.path().join("manifest.json");
        if !manifest.is_file() {
            continue;
        }
        let slug = entry.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| format!("{}: {e}", manifest.display()))?;
        let value =
            serde_json::from_str(&text).map_err(|e| format!("market/{slug}/manifest.json: {e}"))?;
        result.push((slug, value));
    }
    result.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(result)
}

fn string_field(manifest: &Value, field: &str, slug: &str) -> Result<String, String> {
    manifest
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("market/{slug}/manifest.json has no {field}"))
}

/// 已发布资产名：release JSON（`assets[].name`，可为分页数组）或存放 .tfp 的目录
fn load_published(source: &Path) -> Result<BTreeSet<String>, String> {
    if source.is_dir() {
        let entries =
            std::fs::read_dir(source).map_err(|e| format!("{}: {e}", source.display()))?;
        return Ok(entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tfp"))
            .collect());
    }
    let text = std::fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", source.display()))?;
    Ok(published_names(&value))
}

/// 从 release JSON 中取出 .tfp 资产名
pub fn published_names(value: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut stack = vec![value.get("assets").unwrap_or(value)];
    while let Some(node) = stack.pop() {
        match node {
            Value::Array(items) => stack.extend(items),
            Value::Object(asset) => {
                if let Some(name) = asset.get("name").and_then(Value::as_str)
                    && name.ends_with(".tfp")
                {
                    names.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }
    names
}

fn gh(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("gh")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| {
            format!("failed to run gh ({e}); install the GitHub CLI or pass --published")
        })?;
    if !output.status.success() {
        return Err(format!(
            "gh {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn fetch_published(root: &Path, repository: &str) -> Result<BTreeSet<String>, String> {
    let id = gh(
        root,
        &[
            "api",
            &format!("repos/{repository}/releases/tags/{RELEASE_TAG}"),
            "--jq",
            ".id",
        ],
    )?;
    if !id.chars().all(|c| c.is_ascii_digit()) || id.is_empty() {
        return Err(format!("invalid release id for {repository}: {id}"));
    }
    // 资产按页列出，历史较多时不能只读第一页
    let pages = gh(
        root,
        &[
            "api",
            "--paginate",
            "--slurp",
            &format!("repos/{repository}/releases/{id}/assets"),
        ],
    )?;
    let value: Value = serde_json::from_str(&pages).map_err(|e| e.to_string())?;
    Ok(published_names(&value))
}

/// 上次成功发布的提交：Plugins 工作流在 dev 上最近一次成功运行的提交
fn last_publication(root: &Path, repository: &str) -> Result<String, String> {
    let sha = gh(
        root,
        &[
            "run",
            "list",
            "-R",
            repository,
            "--workflow",
            "plugins.yml",
            "--branch",
            "dev",
            "--status",
            "success",
            "--limit",
            "1",
            "--json",
            "headSha",
            "--jq",
            ".[0].headSha // empty",
        ],
    )?;
    if sha.is_empty() {
        return Err("no successful plugin publication found; pass --base".to_owned());
    }
    Ok(sha)
}

#[cfg(test)]
#[path = "plugin_versions_test.rs"]
mod tests;
