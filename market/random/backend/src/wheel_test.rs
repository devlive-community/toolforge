use super::*;

use crate::ops::Candidate;

fn candidates(names: &[&str]) -> Vec<Candidate> {
    names
        .iter()
        .map(|name| Candidate {
            name: name.to_string(),
            weight: 1,
        })
        .collect()
}

#[test]
fn segments_split_evenly_for_equal_weights() {
    let segments = segments(&candidates(&["a", "b", "c", "d"]));
    assert_eq!(segments.len(), 4);
    for segment in &segments {
        assert!((segment.end - segment.start - 90.0).abs() < 1e-9);
    }
    assert!((segments[0].start - 0.0).abs() < 1e-9);
    assert!((segments[3].end - 360.0).abs() < 1e-9);
}

#[test]
fn segments_follow_weight_ratios() {
    let items = vec![
        Candidate {
            name: "a".into(),
            weight: 3,
        },
        Candidate {
            name: "b".into(),
            weight: 1,
        },
    ];
    let segments = segments(&items);
    assert!((segments[0].end - segments[0].start - 270.0).abs() < 1e-9);
    assert!((segments[1].end - segments[1].start - 90.0).abs() < 1e-9);
}

#[test]
fn palette_cycles_for_many_items() {
    let names: Vec<String> = (0..12).map(|i| format!("n{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let segments = segments(&candidates(&names));
    assert_eq!(segments[0].color, segments[8].color, "palette cycles");
}

#[test]
fn svg_contains_sectors_pointer_and_labels() {
    let segments = segments(&candidates(&["张三", "李四", "王五"]));
    let winners = vec!["李四".to_string()];
    let svg = svg(&segments, &winners);
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("polygon"), "pointer");
    assert!(svg.contains("张三"));
    assert!(svg.contains("李四"));
    // 中奖扇区描边加粗
    assert!(svg.contains("stroke-width='5'"));
}

#[test]
fn long_labels_truncated() {
    let segments = segments(&candidates(&["很长很长的名字超过十个字会被截断处理"]));
    let svg = svg(&segments, &[]);
    assert!(!svg.contains("会被截断处理"), "truncated to 10 chars");
    assert!(svg.contains("很长很长的名字超过十"));
}

#[test]
fn zero_weights_fall_back_to_uniform() {
    let items: Vec<Candidate> = vec![
        Candidate {
            name: "a".into(),
            weight: 0,
        },
        Candidate {
            name: "b".into(),
            weight: 0,
        },
    ];
    let segments = segments(&items);
    assert!((segments[0].end - segments[0].start - 180.0).abs() < 1e-9);
}
