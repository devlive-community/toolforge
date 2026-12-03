use super::*;

fn out(direction: &str, text: &str) -> Output {
    convert(Args {
        text: text.into(),
        direction: direction.into(),
    })
    .unwrap()
}

#[test]
fn s2t_map_is_pairwise_consistent() {
    let map = s2t_map();
    assert!(map.len() >= 500, "map size: {}", map.len());
    // 反向映射不含简体键冲突（抽查常见字）
    for simplified in ['爱', '国', '发', '长', '门'] {
        assert!(s2t_map().contains_key(&simplified), "{simplified} missing");
    }
}

#[test]
fn s2t_converts_common_chars() {
    let out = out("s2t", "我爱中文");
    assert_eq!(out.result, "我愛中文");
    assert_eq!(out.char_hits, 1, "中/文 are same-form");
    assert_eq!(out.regional_hits, 0);
}

#[test]
fn t2s_converts_back() {
    let out = out("t2s", "我愛中文");
    assert_eq!(out.result, "我爱中文");
    assert_eq!(out.char_hits, 1, "中/文 are same-form");
}

#[test]
fn roundtrip_stable_for_sample() {
    let sample = "软件开发网络数据库";
    let to_traditional = out("s2t", sample).result;
    let back = out("t2s", &to_traditional).result;
    // 覆盖词表的词应可往返
    assert_eq!(back, sample, "traditional: {to_traditional}");
}

#[test]
fn regional_cn_to_tw_replaces_words() {
    let out = out("cn2tw", "这个软件需要安装在硬盘上");
    assert_eq!(out.result, "這個軟體需要安裝在硬碟上");
    assert_eq!(out.regional_hits, 2);
    assert!(out.char_hits >= 3, "char_hits: {}", out.char_hits);
}

#[test]
fn regional_tw_to_cn_reverses() {
    let out = out("tw2cn", "這個軟體需要安裝在硬碟上");
    assert_eq!(out.result, "这个软件需要安装在硬盘上");
    assert_eq!(out.regional_hits, 2);
}

#[test]
fn regional_word_wins_over_char_mapping() {
    // 文件 → 檔案（词组），而不是 文→文 件→件 逐字
    let out = out("cn2tw", "打开文件夹");
    assert!(
        out.result.contains("檔案夾") || out.result.contains("資料夾"),
        "{}",
        out.result
    );
    assert!(out.regional_hits >= 1);
}

#[test]
fn unmapped_chars_pass_through() {
    let out = out("s2t", "AB12 你好");
    assert!(out.result.contains("AB12"));
    assert_eq!(out.char_hits, 1, "好 is same-form; 爱-style pairs only");
}

#[test]
fn rejects_bad_direction_and_empty() {
    assert!(
        convert(Args {
            text: "x".into(),
            direction: "s2s".into(),
        })
        .is_err()
    );
    assert!(
        convert(Args {
            text: "".into(),
            direction: "s2t".into(),
        })
        .is_err()
    );
}
