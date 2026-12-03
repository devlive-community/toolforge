//! 仓库自动化入口：`cargo xtask <command>`。
//!
//! 本地与 CI 执行完全相同的检查，保证「本地通过 = CI 通过」。

mod check;
mod interfaces;
mod manifests;
mod notes;
mod plugin;
mod plugin_versions;
mod release_dates;
mod rules;
mod sidecar;
mod version;

use std::process::ExitCode;

const HELP: &str = "\
Usage: cargo xtask <command>

Commands:
  check [part] [--fast]   Run the checks CI runs; part = rules | rust | web | app (default: all)
                          app checks everything except online plugins (market/), for app releases
                          --fast skips the web build
  rules                   Scan the repository for convention violations only
  version                 Print the current app version
  cli-sidecar [--target <triple>]
                          Build tfp in release mode and copy it to
                          apps/desktop/src-tauri/binaries/tfp-<triple> for tauri.release.conf.json
  bump <version>          Set the app version in package.json files and Cargo.toml
                          (releases are published with scripts/release.sh)
  notes [ref] [tag]       Print release notes (commit history since the previous v* tag) for ref
                          (default HEAD); tag names the release for the compare link
  plugin keygen <file>    Create an ed25519 signing key for plugin packages (prints the public key)
  plugin pack <slug> [--out dir] [--key-id id] [--unsigned]
                          Build market/<slug> into a .tfp package (default out: dist/plugins);
                          signs with the base64 key in TOOLFORGE_PLUGIN_KEY unless --unsigned
  plugin sign <file> --out <dir> [--key-id id]\n                          Sign a prebuilt unsigned candidate without running child processes\n  plugin verify <dir>     Verify every .tfp has a trusted official signature\n  plugin index <dir> <stats-base-url> --source-commit <sha> --generation <n>\n                          [--merge <registry.json>] [--merge-catalog <catalog.json>]
                          Write <dir>/registry.json listing the .tfp packages in <dir>,
                          keeping other plugins from an existing index when --merge is given
  plugin versions [--base <rev>] [--published <release.json|dir>]... [--pending <file>] [--fix]
                          Fail when a published online plugin changed (its directory, the plugin
                          SDK or the crates its backend compiles) without a version bump since
                          <rev> (default: the last publication); --fix bumps every such plugin
  help                    Show this message
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("check") => {
            let fast = args.iter().any(|a| a == "--fast");
            match args
                .iter()
                .skip(1)
                .find(|a| !a.starts_with("--"))
                .map(String::as_str)
            {
                None => check::run(check::Part::All, fast),
                Some("rules") => check::run(check::Part::Rules, fast),
                Some("rust") => check::run(check::Part::Rust, fast),
                Some("web") => check::run(check::Part::Web, fast),
                Some("app") => check::run(check::Part::App, fast),
                Some(other) => Err(format!("unknown check part `{other}`\n\n{HELP}")),
            }
        }
        Some("rules") => rules::run(&check::workspace_root()),
        Some("cli-sidecar") => {
            let target = args
                .iter()
                .position(|a| a == "--target")
                .and_then(|i| args.get(i + 1))
                .map(String::as_str);
            sidecar::build(&check::workspace_root(), target).map(|_| ())
        }
        Some("version") => {
            version::current_version(&check::workspace_root()).map(|v| println!("{v}"))
        }
        Some("bump") => match args.get(1) {
            Some(v) => version::bump(&check::workspace_root(), v),
            None => Err(format!("missing version\n\n{HELP}")),
        },
        Some("notes") => notes::run(
            &check::workspace_root(),
            args.get(1).map(String::as_str),
            args.get(2).map(String::as_str),
        )
        .map(|notes| print!("{notes}")),
        Some("plugin") => {
            let flag = |name: &str| {
                args.iter()
                    .position(|a| a == name)
                    .and_then(|i| args.get(i + 1))
                    .cloned()
            };
            match (args.get(1).map(String::as_str), args.get(2)) {
                (Some("keygen"), Some(out)) => plugin::keygen(std::path::Path::new(out)),
                (Some("sign"), Some(input)) => {
                    let out = flag("--out").ok_or_else(|| "missing --out directory".to_owned());
                    out.and_then(|out| {
                        plugin::sign(
                            std::path::Path::new(input),
                            std::path::Path::new(&out),
                            &flag("--key-id").unwrap_or_else(|| plugin::DEFAULT_KEY_ID.into()),
                        )
                        .map(|_| ())
                    })
                }
                (Some("verify"), Some(dir)) => plugin::verify(std::path::Path::new(dir)),
                (Some("index"), Some(dir)) => match args.get(3) {
                    Some(base) => {
                        let merge = flag("--merge").map(std::path::PathBuf::from);
                        let previous = flag("--merge-catalog").map(std::path::PathBuf::from);
                        let source = flag("--source-commit").unwrap_or_default();
                        let generation = flag("--generation")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                        // 各版本发布时间从仓库历史推断（失败时为空，不阻止发布）
                        let dates = release_dates::from_git(&check::workspace_root(), &source);
                        plugin::index(
                            std::path::Path::new(dir),
                            base,
                            merge.as_deref(),
                            previous.as_deref(),
                            &source,
                            generation,
                            &dates,
                        )
                        .map(|_| ())
                    }
                    None => Err(format!("missing base url\n\n{HELP}")),
                },
                (Some("versions"), _) => plugin_versions::run(
                    &check::workspace_root(),
                    &plugin_versions::Options {
                        base: flag("--base"),
                        published: args
                            .iter()
                            .enumerate()
                            .filter(|(_, a)| *a == "--published")
                            .filter_map(|(i, _)| args.get(i + 1))
                            .map(std::path::PathBuf::from)
                            .collect(),
                        pending: flag("--pending").map(std::path::PathBuf::from),
                        fix: args.iter().any(|a| a == "--fix"),
                    },
                ),
                (Some("pack"), Some(slug)) => {
                    let root = check::workspace_root();
                    plugin::pack(
                        &root,
                        &plugin::PackOptions {
                            slug: slug.clone(),
                            out: flag("--out")
                                .map_or_else(|| root.join("dist/plugins"), Into::into),
                            key_id: flag("--key-id")
                                .unwrap_or_else(|| plugin::DEFAULT_KEY_ID.to_owned()),
                            unsigned: args.iter().any(|a| a == "--unsigned"),
                        },
                    )
                    .map(|_| ())
                }
                _ => Err(format!(
                    "usage: cargo xtask plugin keygen <file> | pack <slug> | versions\n\n{HELP}"
                )),
            }
        }
        Some("help") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("\n\x1b[31merror:\x1b[0m {message}");
            ExitCode::FAILURE
        }
    }
}
