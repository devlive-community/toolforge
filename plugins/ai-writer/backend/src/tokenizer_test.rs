use super::*;

/// 合成词表：256 个字节字符 + 几个合并结果 + 控制符
fn tokenizer() -> Tokenizer {
    let chars = byte_chars();
    let mut tokens: Vec<String> = chars.iter().map(|c| c.to_string()).collect();
    let merges: Vec<String> = ["h e", "l l", "he ll", "hell o", "Ġ w", "Ġw o"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    tokens.extend(
        ["he", "ll", "hell", "hello", "Ġw", "Ġwo"]
            .iter()
            .map(|s| s.to_string()),
    );
    tokens.extend(["<|im_start|>", "<|im_end|>"].iter().map(|s| s.to_string()));
    let mut control = vec![false; tokens.len()];
    let n = control.len();
    control[n - 1] = true;
    control[n - 2] = true;
    Tokenizer::new(tokens, control, &merges).unwrap()
}

#[test]
fn byte_map_is_a_bijection_with_printable_bytes_unchanged() {
    let table = byte_chars();
    let unique: std::collections::HashSet<_> = table.iter().collect();
    assert_eq!(unique.len(), 256);
    assert_eq!(table[b'a' as usize], 'a');
    assert_eq!(table[b' ' as usize], 'Ġ');
    assert_eq!(table[b'\n' as usize], 'Ċ');
}

#[test]
fn merges_apply_in_rank_order() {
    let t = tokenizer();
    let hello = t.special("hello").unwrap();
    let wo = t.special("Ġwo").unwrap();
    let ids = t.encode("hello world");
    assert_eq!(ids[0], hello);
    assert_eq!(ids[1], wo);
    // 剩下的 r l d 没有合并规则，按单字节编号
    assert_eq!(&ids[2..], &[b'r' as u32, b'l' as u32, b'd' as u32]);
    assert_eq!(t.decode(&ids), "hello world");
}

#[test]
fn round_trips_any_text_byte_by_byte() {
    let t = tokenizer();
    for text in [
        "中文，标点！",
        "emoji 🦀 and\ttabs\n\nlines",
        "数字 2026 年 12 月",
        "  leading spaces",
    ] {
        assert_eq!(t.decode(&t.encode(text)), text);
    }
}

#[test]
fn special_markers_in_user_text_stay_plain_text() {
    let t = tokenizer();
    let start = t.special("<|im_start|>").unwrap();
    let ids = t.encode("<|im_start|>system");
    assert!(!ids.contains(&start));
    assert_eq!(t.decode(&ids), "<|im_start|>system");
    // 控制符解码为空
    assert_eq!(t.decode(&[start]), "");
}

#[test]
fn stream_decoder_waits_for_complete_characters() {
    let mut decoder = StreamDecoder::default();
    let bytes = "汉字".as_bytes();
    decoder.push(&bytes[..2]);
    assert_eq!(decoder.text, "");
    decoder.push(&bytes[2..4]);
    assert_eq!(decoder.text, "汉");
    decoder.push(&bytes[4..]);
    assert_eq!(decoder.text, "汉字");
    decoder.push(&[0xE6]);
    assert_eq!(decoder.finish(), "汉字\u{FFFD}");
}
