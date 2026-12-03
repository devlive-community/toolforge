//! 大转盘：按权重分配扇区角度、调色板着色、SVG 绘制（指针固定顶部，
//! 中奖扇区描边高亮）。

use serde::Serialize;

use crate::ops::Candidate;

const PALETTE: &[&str] = &[
    "#7c8cf8", "#8fd0a8", "#f8c87c", "#f49cb0", "#7cc9f8", "#c8a8f8", "#a8e0c0", "#f8b890",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub label: String,
    pub weight: u32,
    /// 起始角（度，0 = 正上，顺时针）
    pub start: f64,
    pub end: f64,
    pub color: &'static str,
}

/// 扇区角度按权重比例分配；权重全 0 时均分
pub fn segments(items: &[Candidate]) -> Vec<Segment> {
    let total: u64 = items.iter().map(|c| c.weight as u64).sum();
    let uniform = total == 0;
    let mut start = 0.0f64;
    items
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            let sweep = if uniform {
                360.0 / items.len() as f64
            } else {
                candidate.weight as f64 / total as f64 * 360.0
            };
            let segment = Segment {
                label: candidate.name.clone(),
                weight: candidate.weight,
                start,
                end: start + sweep,
                color: PALETTE[index % PALETTE.len()],
            };
            start += sweep;
            segment
        })
        .collect()
}

/// 极坐标 → 直角坐标（0 度 = 正上，顺时针）
fn polar(cx: f64, cy: f64, r: f64, degrees: f64) -> (f64, f64) {
    let radians = (degrees - 90.0).to_radians();
    (cx + r * radians.cos(), cy + r * radians.sin())
}

/// 扇区路径（外弧 + 两半径）
fn sector_path(cx: f64, cy: f64, r: f64, start: f64, end: f64) -> String {
    let (x1, y1) = polar(cx, cy, r, start);
    let (x2, y2) = polar(cx, cy, r, end);
    let large = if end - start > 180.0 { 1 } else { 0 };
    format!(
        "M {cx} {cy} L {x1:.2} {y1:.2} A {r} {r} 0 {large} 1 {x2:.2} {y2:.2} Z",
        cx = cx,
        cy = cy,
        r = r,
        x1 = x1,
        y1 = y1,
        x2 = x2,
        y2 = y2,
        large = large,
    )
}

/// 绘制转盘：500×500，指针固定正上
pub fn svg(segments: &[Segment], winners: &[String]) -> String {
    let cx = 250.0f64;
    let cy = 250.0f64;
    let r = 200.0f64;
    let mut body = String::new();
    for segment in segments {
        let mid = (segment.start + segment.end) / 2.0;
        let highlighted = winners.contains(&segment.label);
        // 文字沿半径方向
        let (tx, ty) = polar(cx, cy, r * 0.62, mid);
        let rotation = if mid > 90.0 && mid < 270.0 {
            mid + 180.0
        } else {
            mid
        };
        let (lx, ly) = polar(cx, cy, r, segment.start);
        let (lx2, ly2) = polar(cx, cy, r, segment.end);
        let _ = (lx, ly, lx2, ly2);
        body.push_str(&format!(
            r#"<path d='{path}' fill='{color}' stroke='#ffffff' stroke-width='{stroke}'/>"#,
            path = sector_path(cx, cy, r, segment.start, segment.end),
            color = segment.color,
            stroke = if highlighted { 5 } else { 2 },
        ));
        // 名称（最多 10 字截断，避免长名溢出）
        let label: String = segment.label.chars().take(10).collect();
        body.push_str(&format!(
            r#"<text x='{tx:.2}' y='{ty:.2}' text-anchor='middle' dominant-baseline='middle' font-size='14' fill='#1a1a1a' transform='rotate({rotation:.1} {tx:.2} {ty:.2})'>{label}</text>"#,
            tx = tx,
            ty = ty,
            rotation = rotation,
            label = label,
        ));
    }
    // 中轴与指针
    body.push_str(&format!(
        r#"<circle cx='{cx}' cy='{cy}' r='26' fill='#1c1e22' stroke='#ffffff' stroke-width='3'/>"#,
        cx = cx,
        cy = cy,
    ));
    body.push_str(&format!(
        r#"<polygon points='{cx},{tip} {cx2},{base} {cx3},{base}' fill='#de2910' stroke='#1c1e22' stroke-width='2'/>"#,
        cx = cx,
        tip = 18.0,
        cx2 = cx - 16.0,
        base = 58.0,
        cx3 = cx + 16.0,
    ));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width='500' height='500' viewBox='0 0 500 500'><circle cx='{cx}' cy='{cy}' r='{r}' fill='#f5f6f8' stroke='#e4e6ea' stroke-width='4'/>{body}</svg>"#,
        cx = cx,
        cy = cy,
        r = r,
        body = body,
    )
}

#[cfg(test)]
#[path = "wheel_test.rs"]
mod tests;
