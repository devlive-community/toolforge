use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use serde_json::Value;

use crate::rules;

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("xtask lives in crates/xtask")
        .to_path_buf()
}

struct Step {
    name: &'static str,
    program: &'static str,
    args: &'static [&'static str],
}

const RUST_STEPS: &[Step] = &[
    Step {
        name: "rustfmt",
        program: "cargo",
        args: &["fmt", "--all", "--", "--check"],
    },
    Step {
        name: "clippy",
        program: "cargo",
        args: &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
    },
    Step {
        name: "rust tests",
        program: "cargo",
        args: &["test", "--workspace", "--all-features"],
    },
];

const WEB_STEPS: &[Step] = &[
    Step {
        name: "typecheck",
        program: "pnpm",
        args: &["typecheck"],
    },
    Step {
        name: "eslint",
        program: "pnpm",
        args: &["lint"],
    },
    Step {
        name: "web tests",
        program: "pnpm",
        args: &["-r", "--if-present", "test"],
    },
];

const BUILD_STEPS: &[Step] = &[Step {
    name: "web build",
    program: "pnpm",
    args: &["web:build"],
}];

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    All,
    Rules,
    Rust,
    Web,
    /// 应用发布用：除在线插件（market/）外的全部检查。在线插件独立编译、由 PR CI 与
    /// plugins.yml 检查和发布，不进入应用安装包
    App,
}

/// 在线插件所在目录：不属于应用本体
const MARKET: &str = "market/";

/// 逐步执行检查；子进程继承终端输出，耗时步骤的日志实时可见。
pub fn run(part: Part, fast: bool) -> Result<(), String> {
    let root = workspace_root();
    let started = Instant::now();

    if matches!(part, Part::All | Part::Rules | Part::App) {
        stage("convention rules");
        rules::run(&root)?;
    }

    let mut steps: Vec<OwnedStep> = Vec::new();
    if matches!(part, Part::All | Part::Rust) {
        steps.extend(RUST_STEPS.iter().map(OwnedStep::from));
    }
    if matches!(part, Part::All | Part::Web) {
        steps.extend(WEB_STEPS.iter().map(OwnedStep::from));
        if !fast {
            steps.extend(BUILD_STEPS.iter().map(OwnedStep::from));
        }
    }
    if part == Part::App {
        steps.extend(app_steps(&app_packages(&root)?, fast));
    }
    for step in steps {
        stage(step.name);
        let begin = Instant::now();
        let status = Command::new(program(step.program))
            .args(&step.args)
            .current_dir(&root)
            .status()
            .map_err(|e| format!("failed to spawn `{}`: {e}", step.program))?;
        if !status.success() {
            return Err(format!("`{}` failed", step.name));
        }
        println!(
            "\x1b[32m✓\x1b[0m {} ({:.1}s)",
            step.name,
            begin.elapsed().as_secs_f32()
        );
    }

    println!(
        "\n\x1b[32mAll checks passed\x1b[0m in {:.1}s",
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

/// 参数在运行时确定的检查步骤
pub struct OwnedStep {
    pub name: &'static str,
    pub program: &'static str,
    pub args: Vec<String>,
}

impl From<&Step> for OwnedStep {
    fn from(step: &Step) -> Self {
        Self {
            name: step.name,
            program: step.program,
            args: step.args.iter().map(|a| (*a).to_owned()).collect(),
        }
    }
}

/// 应用本体的检查：Rust 只检查给定的包，前端排除在线插件的界面包
pub fn app_steps(packages: &[String], fast: bool) -> Vec<OwnedStep> {
    let owned = |args: &[&str]| args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
    let selected: Vec<String> = packages
        .iter()
        .flat_map(|p| ["-p".to_owned(), p.clone()])
        .collect();
    let mut clippy = owned(&["clippy"]);
    clippy.extend(selected.iter().cloned());
    clippy.extend(owned(&[
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    ]));
    let mut test = owned(&["test"]);
    test.extend(selected);
    test.extend(owned(&["--all-features"]));
    let without_market = format!("!./{MARKET}**");
    let mut steps = vec![
        OwnedStep::from(&RUST_STEPS[0]),
        OwnedStep {
            name: "clippy (app)",
            program: "cargo",
            args: clippy,
        },
        OwnedStep {
            name: "rust tests (app)",
            program: "cargo",
            args: test,
        },
        OwnedStep {
            name: "typecheck (app)",
            program: "pnpm",
            args: owned(&[
                "-r",
                "--workspace-concurrency=4",
                "--filter",
                &without_market,
                "typecheck",
            ]),
        },
        OwnedStep {
            name: "eslint (app)",
            program: "pnpm",
            args: owned(&[
                "exec",
                "eslint",
                "apps",
                "packages",
                "plugins",
                "--max-warnings",
                "0",
            ]),
        },
        OwnedStep {
            name: "web tests (app)",
            program: "pnpm",
            args: owned(&["-r", "--if-present", "--filter", &without_market, "test"]),
        },
    ];
    if !fast {
        steps.extend(BUILD_STEPS.iter().map(OwnedStep::from));
    }
    steps
}

/// 工作区中除在线插件外的全部包
fn app_packages(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("failed to run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(select_app_packages(root, &metadata))
}

/// 从 cargo metadata 中选出 manifest 不在 market/ 下的包
pub fn select_app_packages(root: &Path, metadata: &Value) -> Vec<String> {
    let mut packages: Vec<String> = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|package| {
            let manifest = Path::new(package["manifest_path"].as_str().unwrap_or_default());
            let relative = manifest.strip_prefix(root).unwrap_or(manifest);
            !relative
                .to_string_lossy()
                .replace('\\', "/")
                .starts_with(MARKET)
        })
        .filter_map(|package| package["name"].as_str().map(str::to_owned))
        .collect();
    packages.sort();
    packages
}

fn stage(name: &str) {
    println!("\n\x1b[1;36m==> {name}\x1b[0m");
}

/// Windows 上 pnpm 是 .cmd 脚本
fn program(name: &str) -> String {
    if cfg!(windows) && name == "pnpm" {
        "pnpm.cmd".into()
    } else {
        name.into()
    }
}

#[cfg(test)]
#[path = "check_test.rs"]
mod tests;
