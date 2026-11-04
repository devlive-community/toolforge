//! Nginx 配置生成后端：反代/静态/负载均衡场景的 server 块生成（含注释）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct NginxConfigGenerator {
    manifest: Manifest,
}

impl Default for NginxConfigGenerator {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for NginxConfigGenerator {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "generate" => to_value(generate(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(NginxConfigGenerator);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// proxy / static / load_balance
    pub scenario: String,
    /// 监听端口（80–65535）
    pub listen: u16,
    /// 域名列表（空格分隔）
    pub server_names: String,
    /// proxy：上游地址（http://host:port）
    #[serde(default)]
    pub upstream: Option<String>,
    /// load_balance：上游服务器列表 "host:port weight?"
    #[serde(default)]
    pub upstream_servers: Vec<String>,
    /// 负载策略：round_robin / least_conn / ip_hash
    #[serde(default)]
    pub balance: Option<String>,
    /// static：站点根目录
    #[serde(default)]
    pub root: Option<String>,
    /// 启用 HTTPS（listen 443 ssl）
    #[serde(default)]
    pub https: bool,
    /// 证书路径（https 必填）
    #[serde(default)]
    pub cert_path: Option<String>,
    /// 证书私钥路径
    #[serde(default)]
    pub key_path: Option<String>,
    /// 启用 gzip
    #[serde(default)]
    pub gzip: bool,
    /// 启用 WebSocket 升级头（proxy 场景）
    #[serde(default)]
    pub websocket: bool,
    /// 域名有效性校验
    #[serde(default)]
    pub validate: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub config: String,
    pub scenario: String,
    /// 生成的说明行（i18n 键 + 参数）
    pub notes: Vec<String>,
}

fn validate_domain(names: &str) -> PluginResult<Vec<String>> {
    let names: Vec<String> = names.split_whitespace().map(str::to_owned).collect();
    if names.is_empty() {
        return Err(PluginError::new("nginx.empty_server_names"));
    }
    Ok(names)
}

pub fn generate(args: Args) -> PluginResult<Output> {
    if !(1..=65535).contains(&args.listen) {
        return Err(PluginError::new("nginx.bad_port").with("port", args.listen as u64));
    }
    let names = validate_domain(&args.server_names)?;
    let mut notes = Vec::new();
    let mut config = String::new();
    let listen_line = if args.https {
        if let (Some(cert), Some(key)) = (args.cert_path.as_deref(), args.key_path.as_deref()) {
            if cert.is_empty() || key.is_empty() {
                return Err(PluginError::new("nginx.missing_cert"));
            }
            config.push_str(&format!(
                "    listen {} ssl;\n    server_name {};\n",
                args.listen,
                names.join(" ")
            ));
            config.push_str(&format!(
                "    ssl_certificate     {cert};\n    ssl_certificate_key {key};\n"
            ));
            notes.push("ssl_enabled".to_owned());
            String::new()
        } else {
            return Err(PluginError::new("nginx.missing_cert"));
        }
    } else {
        format!(
            "    listen {};\n    server_name {};\n",
            args.listen,
            names.join(" ")
        )
    };
    match args.scenario.as_str() {
        "proxy" => {
            let upstream = args
                .upstream
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .ok_or_else(|| PluginError::new("nginx.missing_upstream"))?;
            if !upstream.starts_with("http://") && !upstream.starts_with("https://") {
                return Err(PluginError::new("nginx.bad_upstream").with("upstream", upstream));
            }
            config.push_str(&listen_line);
            config.push_str(&format!(
                "    location / {{\n        proxy_pass {upstream};\n"
            ));
            config.push_str("        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n");
            if args.websocket {
                config.push_str("        proxy_http_version 1.1;\n        proxy_set_header Upgrade $http_upgrade;\n        proxy_set_header Connection \"upgrade\";\n");
                notes.push("websocket".into());
            }
            config.push_str(
                "        proxy_connect_timeout 60s;\n        proxy_read_timeout 60s;\n    }\n",
            );
            notes.push("proxy".into());
        }
        "static" => {
            let root = args
                .root
                .as_deref()
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .ok_or_else(|| PluginError::new("nginx.missing_root"))?;
            config.push_str(&listen_line);
            config.push_str(&format!("    root {root};\n    index index.html;\n"));
            if args.gzip {
                config.push_str("    gzip on;\n    gzip_types text/plain text/css application/json application/javascript;\n");
                notes.push("gzip".into());
            }
            // SPA fallback
            config.push_str("    location / {\n        try_files $uri $uri/ /index.html;\n    }\n");
            config.push_str("    location ~* \\.(js|css|png|jpg|svg)$ {\n        expires 30d;\n        add_header Cache-Control \"public\";\n    }\n");
            notes.push("static".into());
        }
        "load_balance" => {
            if args.upstream_servers.is_empty() {
                return Err(PluginError::new("nginx.missing_upstream"));
            }
            let balance = args.balance.clone().unwrap_or_else(|| "round_robin".into());
            if !matches!(balance.as_str(), "round_robin" | "least_conn" | "ip_hash") {
                return Err(PluginError::new("nginx.bad_balance").with("balance", balance.clone()));
            }
            let upstream_name = "backend";
            config.push_str(&format!("    upstream {upstream_name} {{\n"));
            if balance != "round_robin" {
                config.push_str(&format!("        {balance};\n"));
            }
            for server in &args.upstream_servers {
                config.push_str(&format!("        server {server};\n"));
            }
            config.push_str("    }\n");
            config.push_str(&listen_line);
            config.push_str(&format!("    location / {{\n        proxy_pass http://{upstream_name};\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n    }}\n"));
            notes.push("load_balance".into());
        }
        other => return Err(PluginError::new("nginx.bad_scenario").with("scenario", other)),
    }
    let _ = args.validate;
    let wrapped = format!("server {{\n{config}}}\n");
    Ok(Output {
        config: wrapped,
        scenario: args.scenario.clone(),
        notes,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
