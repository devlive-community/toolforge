//! 保存界面生成的长图：界面不能直接写二进制文件，PNG 以 base64 传给后端解码后写入
//! 用户在保存对话框中选择的路径。

use serde::Deserialize;
use tf_plugin_api::{PluginError, PluginResult};
use tf_plugin_guest::net;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveArgs {
    /// `data:image/png;base64,…`
    pub data_uri: String,
    pub path: String,
}

pub fn save_image(args: SaveArgs) -> PluginResult<()> {
    let bytes = decode_png(&args.data_uri)?;
    net::write_file(&args.path, &bytes)
        .map_err(|e| PluginError::new("md.write_failed").with("detail", e.code))
}

/// 解码 PNG data URI，并确认内容确实是 PNG
pub fn decode_png(uri: &str) -> PluginResult<Vec<u8>> {
    let bad = || PluginError::new("md.bad_image");
    let encoded = uri.strip_prefix("data:image/png;base64,").ok_or_else(bad)?;
    let bytes = encoded.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err(bad());
    }
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let last = bytes.len() / 4 - 1;
    for (index, chunk) in bytes.chunks(4).enumerate() {
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        // 只有最后一组可以带 1–2 个填充
        if pad > 2 || (pad > 0 && index != last) {
            return Err(bad());
        }
        let mut triple = 0u32;
        for (position, &c) in chunk.iter().enumerate() {
            let digit = if position >= 4 - pad {
                0
            } else {
                value(c).ok_or_else(bad)?
            };
            triple = (triple << 6) | digit;
        }
        out.extend_from_slice(
            &[(triple >> 16) as u8, (triple >> 8) as u8, triple as u8][..3 - pad],
        );
    }
    if !out.starts_with(PNG_SIGNATURE) {
        return Err(bad());
    }
    Ok(out)
}

#[cfg(test)]
#[path = "image_test.rs"]
mod tests;
