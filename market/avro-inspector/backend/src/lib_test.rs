use super::*;
use serde_json::json;

fn write_avro(path: &std::path::Path) -> std::path::PathBuf {
    let schema = r#"{"type":"record","name":"User","fields":[{"name":"id","type":"long"},{"name":"name","type":"string"}]}"#;
    let mut data = Vec::new();
    data.extend_from_slice(&OCF_MAGIC);
    // 元数据 map：2 条
    let write_long = |out: &mut Vec<u8>, mut value: i64| {
        value = (value << 1) ^ (value >> 63); // zigzag encode
        loop {
            if value & !0x7f == 0 {
                out.push(value as u8);
                break;
            }
            out.push(((value & 0x7f) as u8) | 0x80);
            value >>= 7;
        }
    };
    let write_bytes = |out: &mut Vec<u8>, text: &str| {
        write_long(out, text.len() as i64);
        out.extend_from_slice(text.as_bytes());
    };
    write_long(&mut data, 2);
    write_bytes(&mut data, "avro.schema");
    write_bytes(&mut data, schema);
    write_bytes(&mut data, "avro.codec");
    write_bytes(&mut data, "null");
    // sync marker 16 字节
    data.extend_from_slice(&[7u8; 16]);
    // 一个块：count=0 + size=0 + sync（仅验证块扫描不会越界）
    write_long(&mut data, 0);
    write_long(&mut data, 0);
    data.extend_from_slice(&[9u8; 16]);
    std::fs::write(path, &data).unwrap();
    path.to_path_buf()
}

#[test]
fn parses_ocf_header_and_metadata() {
    let root = std::env::temp_dir().join(format!("tf-avro-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = write_avro(&root.join("data.avro"));
    let out = inspect(Args {
        path: path.to_string_lossy().into_owned(),
    })
    .unwrap();
    assert_eq!(out.format, "ocf");
    let ocf = out.ocf.unwrap();
    assert_eq!(ocf.codec, "null");
    assert_eq!(ocf.block_count, 1);
    let summary = ocf.schema_summary.unwrap();
    assert_eq!(summary.name.as_deref(), Some("User"));
    assert_eq!(summary.fields.len(), 2);
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn parses_avsc_schema() {
    let root = std::env::temp_dir().join(format!("tf-avsc-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("schema.avsc");
    std::fs::write(
        &path,
        r#"{"type":"record","name":"Point","fields":[{"name":"x","type":"double"},{"name":"y","type":"double","default":0}]}"#,
    )
    .unwrap();
    let out = inspect(Args {
        path: path.to_string_lossy().into_owned(),
    })
    .unwrap();
    assert_eq!(out.format, "avsc");
    let avsc = out.avsc.unwrap();
    assert_eq!(avsc.name.as_deref(), Some("Point"));
    assert_eq!(avsc.fields.len(), 2);
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn rejects_bad_inputs() {
    let err = inspect(Args {
        path: "/nonexistent/f.avro".into(),
    })
    .unwrap_err();
    assert!(matches!(
        err.code.as_str(),
        "avro.read_failed" | "fs.not_found"
    ));
    let root = std::env::temp_dir().join(format!("tf-avro-bad-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("bad.avro");
    std::fs::write(&path, b"not avro data at all").unwrap();
    let err = inspect(Args {
        path: path.to_string_lossy().into_owned(),
    })
    .unwrap_err();
    assert_eq!(err.code, "avro.bad_magic");
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn dispatches_via_plugin() {
    assert_eq!(
        AvroInspector::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&AvroInspector::default()).unwrap();
    assert_eq!(checked, 1);
}
