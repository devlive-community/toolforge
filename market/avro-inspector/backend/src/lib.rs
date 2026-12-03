//! Avro OCF 与 .avsc 检查后端：容器头（magic/元数据/sync marker/编解码器）
//! 与 schema 类型树解析。记录解码与 Reader Schema Resolution 首版不含。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};
use tf_plugin_guest::net;

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct AvroInspector {
    manifest: Manifest,
}

impl Default for AvroInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for AvroInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "inspect" => to_value(inspect(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(AvroInspector);

const MAX_FILE: u64 = 8 * 1024 * 1024;
const OCF_MAGIC: [u8; 4] = *b"Obj\x01";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// .avro 容器或 .avsc schema 的文件路径
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvscField {
    pub name: String,
    /// 字段类型摘要（type 键或类型名）
    pub schema: Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvscOut {
    pub kind: &'static str,
    pub name: Option<String>,
    /// record / enum / fixed / 原生类型
    pub schema_type: Value,
    pub fields: Vec<AvscField>,
    pub valid_json: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcfOut {
    pub kind: &'static str,
    /// avro.map 版本（1）
    pub version: u8,
    pub codec: String,
    /// 元数据键值对（avro.schema 等以字符串呈现）
    pub metadata: Vec<(String, String)>,
    /// 容器内记录的近似条数（按 sync marker 分块计数）
    pub block_count: u64,
    /// 文件内 sync marker 出现次数校验说明
    pub sync_bytes_hex: String,
    /// schema 摘要（解析 avro.schema 元数据）
    pub schema_summary: Option<AvscOut>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub format: String,
    pub avsc: Option<AvscOut>,
    pub ocf: Option<OcfOut>,
}

/// 长度前缀 zigzag varint（Avro long 编码）
fn read_long(data: &[u8], offset: &mut usize) -> Option<i64> {
    let mut result: u64 = 0;
    let mut shift = 0u32;
    while *offset < data.len() {
        let byte = data[*offset];
        *offset += 1;
        result |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            // zigzag decode
            let zigzag = ((result >> 1) as i64) ^ -((result & 1) as i64);
            return Some(zigzag);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
    None
}

fn schema_summary(schema: &Value) -> AvscOut {
    let name = schema
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let schema_type = schema
        .get("type")
        .cloned()
        .unwrap_or_else(|| Value::String("unknown".into()));
    let mut fields = Vec::new();
    if let Some(Value::Array(list)) = schema.get("fields") {
        for field in list {
            if let Some(field_map) = field.as_object() {
                fields.push(AvscField {
                    name: field_map
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                    schema: field_map.get("type").cloned().unwrap_or(Value::Null),
                });
            }
        }
    }
    AvscOut {
        kind: "avsc",
        name,
        schema_type,
        fields,
        valid_json: true,
    }
}

fn parse_avsc_text(text: &str) -> PluginResult<AvscOut> {
    let schema: Value = serde_json::from_str(text)
        .map_err(|e| PluginError::new("avro.bad_schema").with("detail", e.to_string()))?;
    if !schema.is_object() && !schema.is_array() && !schema.is_string() {
        return Err(PluginError::new("avro.bad_schema").with("detail", "not a schema value"));
    }
    Ok(schema_summary(&schema))
}

pub fn inspect(args: Args) -> PluginResult<Output> {
    let size = net::file_size(&args.path)
        .map_err(|e| PluginError::new("avro.read_failed").with("detail", e.code))?;
    if size > MAX_FILE {
        return Err(PluginError::new("avro.too_large").with("max", MAX_FILE));
    }
    let data = net::read_to_end(&args.path, MAX_FILE)
        .map_err(|e| PluginError::new("avro.read_failed").with("detail", e.code))?;
    // .avsc JSON 文件
    let trimmed = String::from_utf8_lossy(&data);
    if trimmed.trim_start().starts_with('{') {
        let avsc = parse_avsc_text(&trimmed)?;
        return Ok(Output {
            format: "avsc".into(),
            avsc: Some(avsc),
            ocf: None,
        });
    }
    // OCF 容器
    if data.len() < 4 || data[0..4] != OCF_MAGIC {
        return Err(
            PluginError::new("avro.bad_magic").with("head", hex(&data[..data.len().min(4)]))
        );
    }
    let mut offset = 4usize;
    // map: 长度（zigzag long）+ 键值对（bytes 字符串）
    let Some(map_count) = read_long(&data, &mut offset) else {
        return Err(PluginError::new("avro.bad_header"));
    };
    if map_count < 0 {
        return Err(PluginError::new("avro.bad_header"));
    }
    let mut metadata: Vec<(String, String)> = Vec::new();
    for _ in 0..map_count {
        let Some(key_len) = read_long(&data, &mut offset) else {
            break;
        };
        if key_len < 0 || offset + key_len as usize > data.len() {
            return Err(PluginError::new("avro.bad_header"));
        }
        let key = String::from_utf8_lossy(&data[offset..offset + key_len as usize]).into_owned();
        offset += key_len as usize;
        let Some(value_len) = read_long(&data, &mut offset) else {
            break;
        };
        if value_len < 0 || offset + value_len as usize > data.len() {
            return Err(PluginError::new("avro.bad_header"));
        }
        let value =
            String::from_utf8_lossy(&data[offset..offset + value_len as usize]).into_owned();
        offset += value_len as usize;
        metadata.push((key, value));
    }
    // 16 字节 sync marker
    if offset + 16 > data.len() {
        return Err(PluginError::new("avro.bad_header"));
    }
    let sync_hex = hex(&data[offset..offset + 16]);
    offset += 16;
    // 块计数：每块 = long count + long size + data + 16 sync
    let mut block_count = 0u64;
    let mut scan = offset;
    while scan + 16 < data.len() {
        let Some(_count) = read_long(&data, &mut scan) else {
            break;
        };
        let Some(_size) = read_long(&data, &mut scan) else {
            break;
        };
        if _size < 0 || scan + _size as usize + 16 > data.len() {
            break;
        }
        scan += _size as usize + 16;
        block_count += 1;
    }
    let codec = metadata
        .iter()
        .find(|(k, _)| k == "avro.codec")
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| "null".into());
    let schema_summary = metadata
        .iter()
        .find(|(k, _)| k == "avro.schema")
        .and_then(|(_, v)| serde_json::from_str::<Value>(v).ok())
        .map(|schema| schema_summary(&schema));
    Ok(Output {
        format: "ocf".into(),
        avsc: None,
        ocf: Some(OcfOut {
            kind: "ocf",
            version: 1,
            codec,
            metadata,
            block_count,
            sync_bytes_hex: sync_hex,
            schema_summary,
        }),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
