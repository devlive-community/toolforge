//! 证件照规格化后端：内置常见规格（一寸/二寸/小二寸/签证等，300DPI
//! 像素换算），把照片按规格比例中心裁切并缩放，采样原图四角主色做
//! 色距阈值背景替换，可选 6 寸相纸排版。人像主体检测（头高对齐）首版
//! 不含，使用整图居中裁切。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};
use tf_plugin_guest::net;

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct IdPhotoMaker {
    manifest: Manifest,
}

impl Default for IdPhotoMaker {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for IdPhotoMaker {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "specs" => to_value(specs()),
            "compose" => to_value(compose(parse_args(args)?)?),
            "save" => to_value(save(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(IdPhotoMaker);

const MAX_IMAGE: u64 = 16 * 1024 * 1024;
const DEFAULT_DPI: u32 = 300;
/// 背景色距阈值（0-255 欧氏距离）
const BG_THRESHOLD: f64 = 60.0;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub id: &'static str,
    /// 宽 mm
    pub width_mm: f64,
    /// 高 mm
    pub height_mm: f64,
    /// 300DPI 像素
    pub width_px: u32,
    pub height_px: u32,
}

fn px(mm: f64, dpi: u32) -> u32 {
    (mm / 25.4 * dpi as f64).round() as u32
}

pub fn specs() -> Vec<Spec> {
    let entries: [(&str, f64, f64); 6] = [
        ("one_inch", 25.0, 35.0),
        ("two_inch", 35.0, 49.0),
        ("small_two_inch", 33.0, 48.0),
        ("visa_35x45", 35.0, 45.0),
        ("exam_standard", 33.0, 48.0),
        ("resume_square", 35.0, 35.0),
    ];
    entries
        .iter()
        .map(|(id, width_mm, height_mm)| Spec {
            id,
            width_mm: *width_mm,
            height_mm: *height_mm,
            width_px: px(*width_mm, DEFAULT_DPI),
            height_px: px(*height_mm, DEFAULT_DPI),
        })
        .collect()
}

/// 解码 `data:image/png;base64,...`；只接受标准 base64 字母表
pub fn decode_png_data_uri(uri: &str) -> PluginResult<Vec<u8>> {
    let encoded = uri
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| PluginError::new("photo.bad_data"))?;
    let value = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let bytes = encoded.as_bytes();
    if bytes.len() % 4 != 0 {
        return Err(PluginError::new("photo.bad_data"));
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 {
            return Err(PluginError::new("photo.bad_data"));
        }
        let mut triple = 0u32;
        for (index, &c) in chunk.iter().enumerate() {
            let digit = if index >= 4 - pad {
                0
            } else {
                value(c).ok_or_else(|| PluginError::new("photo.bad_data"))?
            };
            triple = (triple << 6) | digit;
        }
        let decoded = [(triple >> 16) as u8, (triple >> 8) as u8, triple as u8];
        out.extend_from_slice(&decoded[..3 - pad]);
    }
    Ok(out)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveArgs {
    /// compose 返回的 png / layoutPng
    pub data_uri: String,
    /// 用户在保存对话框中选择的路径
    pub path: String,
}

/// 保存 compose 生成的 PNG：界面无法直接写二进制文件，由后端解码后写入
pub fn save(args: SaveArgs) -> PluginResult<()> {
    let bytes = decode_png_data_uri(&args.data_uri)?;
    net::write_file(&args.path, &bytes)
        .map_err(|e| PluginError::new("photo.write_failed").with("detail", e.code))
}

/// 标准 base64（无依赖实现，输出不换行）
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) as usize & 63] as char);
        out.push(TABLE[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn detect_mime(bytes: &[u8]) -> PluginResult<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Ok("image/gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok("image/webp")
    } else {
        Err(PluginError::new("photo.unknown_format"))
    }
}

/// 采样四角 12×12 区域平均色作为原背景色
fn sample_background(image: &image::RgbaImage) -> [f64; 3] {
    let (width, height) = image.dimensions();
    let corners = [
        (0u32, 0u32),
        (width.saturating_sub(12), 0),
        (0, height.saturating_sub(12)),
        (width.saturating_sub(12), height.saturating_sub(12)),
    ];
    let mut sum = [0f64; 3];
    let mut count = 0f64;
    for (cx, cy) in corners {
        for y in cy..(cy + 12).min(height) {
            for x in cx..(cx + 12).min(width) {
                let pixel = image.get_pixel(x, y);
                sum[0] += pixel[0] as f64;
                sum[1] += pixel[1] as f64;
                sum[2] += pixel[2] as f64;
                count += 1.0;
            }
        }
    }
    if count > 0.0 {
        [sum[0] / count, sum[1] / count, sum[2] / count]
    } else {
        [255.0, 255.0, 255.0]
    }
}

/// 解析 #rrggbb 背景
fn parse_background(color: &str) -> PluginResult<[u8; 3]> {
    let color = color.trim();
    if color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        Ok([
            u8::from_str_radix(&color[1..3], 16).unwrap_or(255),
            u8::from_str_radix(&color[3..5], 16).unwrap_or(255),
            u8::from_str_radix(&color[5..7], 16).unwrap_or(255),
        ])
    } else {
        Err(PluginError::new("photo.bad_color").with("color", color))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeArgs {
    /// 规格 id（specs 返回）
    pub spec: String,
    /// 照片路径
    pub image_path: String,
    /// 目标背景色（#rrggbb，默认白）
    #[serde(default)]
    pub background: Option<String>,
    /// 是否生成 6 寸相纸排版（300DPI，1800×1200）
    #[serde(default)]
    pub layout: Option<bool>,
    /// 背景色距阈值（0-120，默认 60）
    #[serde(default)]
    pub threshold: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeOutput {
    pub spec: String,
    pub width: u32,
    pub height: u32,
    /// 单张 PNG data URI
    pub png: String,
    /// 排版版 PNG data URI（未启用时为空）
    pub layout_png: Option<String>,
    pub layout_width: Option<u32>,
    pub layout_height: Option<u32>,
    /// 背景替换像素比例（0-100，用于判断抠图效果）
    pub replaced_percent: f64,
}

pub fn compose(args: ComposeArgs) -> PluginResult<ComposeOutput> {
    let spec = specs()
        .into_iter()
        .find(|entry| entry.id == args.spec)
        .ok_or_else(|| PluginError::new("photo.unknown_spec").with("spec", args.spec.clone()))?;
    let background = parse_background(args.background.as_deref().unwrap_or("#ffffff"))?;
    let threshold = args.threshold.unwrap_or(BG_THRESHOLD).clamp(10.0, 120.0);
    let size_check = net::file_size(&args.image_path)
        .map_err(|e| PluginError::new("photo.read_failed").with("detail", e.code))?;
    if size_check > MAX_IMAGE {
        return Err(PluginError::new("photo.too_large").with("max", MAX_IMAGE));
    }
    let bytes = net::read_to_end(&args.image_path, MAX_IMAGE)
        .map_err(|e| PluginError::new("photo.read_failed").with("detail", e.code))?;
    detect_mime(&bytes)?;
    let decoded = image::load_from_memory(&bytes)
        .map_err(|e| PluginError::new("photo.bad_image").with("detail", e.to_string()))?;
    if decoded.width().min(decoded.height()) < 50 {
        return Err(PluginError::new("photo.too_small").with("min", 50));
    }
    let original = sample_background(&decoded.to_rgba8());
    // 按规格比例中心裁切
    let target_ratio = spec.width_px as f64 / spec.height_px as f64;
    let (src_w, src_h) = (decoded.width(), decoded.height());
    let (crop_w, crop_h) = if src_w as f64 / src_h as f64 > target_ratio {
        ((src_h as f64 * target_ratio).round() as u32, src_h)
    } else {
        (src_w, (src_w as f64 / target_ratio).round() as u32)
    };
    let crop_x = (src_w - crop_w) / 2;
    let crop_y = (src_h - crop_h) / 2;
    let cropped = image::imageops::crop_imm(&decoded, crop_x, crop_y, crop_w, crop_h).to_image();
    let mut cropped = image::imageops::resize(
        &cropped,
        spec.width_px,
        spec.height_px,
        image::imageops::FilterType::Lanczos3,
    );
    // 背景替换
    let mut replaced = 0u64;
    let total_pixels = spec.width_px as u64 * spec.height_px as u64;
    for (_, _, pixel) in cropped.enumerate_pixels_mut() {
        let distance = ((pixel[0] as f64 - original[0]).powi(2)
            + (pixel[1] as f64 - original[1]).powi(2)
            + (pixel[2] as f64 - original[2]).powi(2))
        .sqrt();
        if distance < threshold {
            pixel[0] = background[0];
            pixel[1] = background[1];
            pixel[2] = background[2];
            replaced += 1;
        }
    }
    let mut png_bytes = Vec::new();
    image::DynamicImage::ImageRgba8(cropped.clone())
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .map_err(|e| PluginError::new("photo.encode_failed").with("detail", e.to_string()))?;
    let png = format!("data:image/png;base64,{}", base64_encode(&png_bytes));
    // 6 寸相纸排版（1800×1200 @300DPI，2 行网格）
    let (layout_png, layout_width, layout_height) = if args.layout.unwrap_or(false) {
        let (paper_w, paper_h) = (1800u32, 1200u32);
        let cols = (paper_w / (spec.width_px + 40)).max(1);
        let rows = (paper_h / (spec.height_px + 40)).max(1);
        let mut paper =
            image::RgbaImage::from_pixel(paper_w, paper_h, image::Rgba([255u8, 255, 255, 255]));
        let margin_x = (paper_w - cols * spec.width_px) / (cols + 1);
        let margin_y = (paper_h - rows * spec.height_px) / (rows + 1);
        for row in 0..rows {
            for col in 0..cols {
                let x = margin_x + col * (spec.width_px + margin_x);
                let y = margin_y + row * (spec.height_px + margin_y);
                image::imageops::overlay(&mut paper, &cropped, x as i64, y as i64);
            }
        }
        let mut layout_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(paper)
            .write_to(
                &mut std::io::Cursor::new(&mut layout_bytes),
                image::ImageFormat::Png,
            )
            .map_err(|e| PluginError::new("photo.encode_failed").with("detail", e.to_string()))?;
        (
            Some(format!(
                "data:image/png;base64,{}",
                base64_encode(&layout_bytes)
            )),
            Some(paper_w),
            Some(paper_h),
        )
    } else {
        (None, None, None)
    };
    Ok(ComposeOutput {
        spec: spec.id.to_owned(),
        width: spec.width_px,
        height: spec.height_px,
        png,
        layout_png,
        layout_width,
        layout_height,
        replaced_percent: (replaced as f64 / total_pixels as f64) * 100.0,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
