//! 域名信息查询（在线安装插件）：经 RDAP 查询注册商、注册与到期日期、状态、DNS 服务器
//! 与 DNSSEC，并如实标注注册局或注册商隐去的隐私信息。顶级域没有 RDAP 时给出 IANA 的
//! 顶级域信息。插件运行在沙箱中只能发 HTTP 请求，不支持 43 端口的 WHOIS。

mod bootstrap;
mod domain;
mod parse;
mod rdap;

use serde_json::Value;
use tf_plugin_api::{Manifest, PluginResult, ToolPlugin, parse_args, to_value, unknown_function};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct DomainLookup {
    manifest: Manifest,
}

impl Default for DomainLookup {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for DomainLookup {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "bootstrap" => to_value(bootstrap::fetch(parse_args(args)?)?),
            "plan" => to_value(domain::plan(parse_args(args)?)?),
            "lookup" => to_value(rdap::lookup(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(DomainLookup);

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
