//! 依赖关系图后端：Cargo.toml（[dependencies]）与 package.json（dependencies）
//! 直接依赖解析 → 树/图数据、循环检测、扇入统计与 Mermaid 导出。
//! 首版仅直接依赖（不含 lockfile 传递闭包），根 = 项目名。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct DepGraph {
    manifest: Manifest,
}

impl Default for DepGraph {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for DepGraph {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "parse" => to_value(parse_deps(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(DepGraph);

const MAX_INPUT: usize = 512 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 清单内容
    pub manifest_text: String,
    /// cargo / npm
    pub kind: String,
    /// 项目名（默认从清单取，缺省 "root"）
    #[serde(default)]
    pub project_name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepNode {
    pub id: String,
    pub version: String,
    /// dev/optional 等标记（Cargo）
    pub scope: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub root: String,
    pub kind: String,
    pub nodes: Vec<DepNode>,
    pub edges: Vec<Edge>,
    pub cycles: Vec<String>,
    /// 被依赖最多的包（首版直接依赖图中为 0，保留接口）
    pub top_fan_in: Vec<String>,
    pub mermaid: String,
}

/// 极简 Cargo.toml [dependencies] / [dev-dependencies] 段解析
fn parse_cargo_toml(text: &str) -> PluginResult<Vec<DepNode>> {
    let mut in_deps = false;
    let mut dev_section = false;
    let mut nodes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = line.starts_with("[dependencies]") || line.starts_with("[dev-dependencies]");
            dev_section = line.starts_with("[dev-dependencies]");
            continue;
        }
        if !in_deps || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim().to_owned();
        let rest = rest.trim();
        let version = if rest.starts_with('"') {
            rest.trim_matches('"')
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"')
                .to_owned()
        } else {
            // 表形式 { version = "…", … }
            let Some(vp) = rest.find("\"version\"") else {
                nodes.push(DepNode {
                    id: name,
                    version: String::new(),
                    scope: dev_section.then(|| "dev".to_owned()),
                });
                continue;
            };
            let after = &rest[vp..];
            let Some(q1) = after.find('"') else { continue };
            let after_q = &after[q1 + 1..];
            let Some(q2) = after_q.find('"') else {
                continue;
            };
            after_q[..q2].to_owned()
        };
        let scope = dev_section.then(|| "dev".to_owned());
        nodes.push(DepNode {
            id: name,
            version,
            scope,
        });
    }
    Ok(nodes)
}

/// package.json 的 dependencies 与 devDependencies
fn parse_package_json(text: &str) -> PluginResult<(Vec<DepNode>, Option<String>)> {
    let root: Value = serde_json::from_str(text)
        .map_err(|e| PluginError::new("deps.bad_json").with("detail", e.to_string()))?;
    let project_name = root.get("name").and_then(Value::as_str).map(str::to_owned);
    let mut nodes = Vec::new();
    for (scope, key) in [("prod", "dependencies"), ("dev", "devDependencies")] {
        if let Some(Value::Object(map)) = root.get(key) {
            for (name, version) in map {
                let version = version.as_str().unwrap_or("").to_owned();
                nodes.push(DepNode {
                    id: name.clone(),
                    version,
                    scope: Some(scope.to_owned()),
                });
            }
        }
    }
    Ok((nodes, project_name))
}

/// 直接依赖图不可能成环，但保留接口并校验自依赖
pub fn detect_cycles(nodes: &[DepNode], edges: &[Edge]) -> Vec<String> {
    let mut cycles = Vec::new();
    for edge in edges {
        if edge.from == edge.to {
            cycles.push(format!("{} → {}", edge.from, edge.from));
        }
    }
    let _ = nodes;
    cycles
}

pub fn parse_deps(args: Args) -> PluginResult<Output> {
    if args.manifest_text.len() > MAX_INPUT {
        return Err(PluginError::new("deps.too_large").with("max", MAX_INPUT));
    }
    let kind = args.kind.to_lowercase();
    let (nodes, edges, root_name) = match kind.as_str() {
        "cargo" => {
            let nodes = parse_cargo_toml(&args.manifest_text)?;
            let root = args.project_name.clone().unwrap_or_else(|| "root".into());
            let edges: Vec<Edge> = nodes
                .iter()
                .map(|n| Edge {
                    from: root.clone(),
                    to: n.id.clone(),
                })
                .collect();
            (nodes, edges, root)
        }
        "npm" => {
            let (nodes, project_name) = parse_package_json(&args.manifest_text)?;
            let root = args
                .project_name
                .or(project_name)
                .unwrap_or_else(|| "root".into());
            let edges: Vec<Edge> = nodes
                .iter()
                .map(|n| Edge {
                    from: root.clone(),
                    to: n.id.clone(),
                })
                .collect();
            (nodes, edges, root)
        }
        other => return Err(PluginError::new("deps.bad_kind").with("kind", other)),
    };
    let cycles = detect_cycles(&nodes, &edges);
    let mut mermaid = String::from("flowchart TD\n");
    mermaid.push_str(&format!("  {}[\"{}\"]\n", sanitize(&root_name), root_name));
    for node in &nodes {
        mermaid.push_str(&format!(
            "  {}[\"{} {}\"]\n",
            sanitize(&node.id),
            node.id,
            node.version
        ));
    }
    for edge in &edges {
        mermaid.push_str(&format!(
            "  {} --> {}\n",
            sanitize(&edge.from),
            sanitize(&edge.to)
        ));
    }
    Ok(Output {
        root: root_name,
        kind: kind.clone(),
        nodes,
        edges,
        cycles,
        top_fan_in: Vec::new(),
        mermaid,
    })
}

fn sanitize(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
