use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};

use arrow_array::{
    BinaryArray, Decimal128Array, Int32Array, Int64Array, ListArray, RecordBatch, StringArray,
    TimestampNanosecondArray, types::Int32Type,
};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::{EnabledStatistics, WriterProperties};
use tf_plugin_api::LogLevel;

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "toolforge-parquet-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Context(AtomicBool);

impl TaskContext for Context {
    fn log(&self, _: LogLevel, _: &str, _: Value) {}
    fn progress(&self, _: u64, _: u64) {}
    fn stage(&self, _: &str) {}
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    fn open_file(&self, _: &str) -> PluginResult<Box<dyn std::io::Read + Send>> {
        unreachable!()
    }
    fn file_size(&self, _: &str) -> PluginResult<u64> {
        unreachable!()
    }
}

fn fixture(path: &str, populated: bool, statistics: EnabledStatistics) {
    use std::sync::Arc;
    let batch = RecordBatch::try_from_iter(vec![
        (
            "id",
            Arc::new(Int64Array::from(vec![9_007_199_254_740_993, 2, 3, 4])) as _,
        ),
        (
            "text",
            Arc::new(StringArray::from(vec![
                None,
                Some(""),
                Some("étude"),
                Some("\""),
            ])) as _,
        ),
        (
            "tags",
            Arc::new(ListArray::from_iter_primitive::<Int32Type, _, _>([
                Some(vec![Some(2), None]),
                Some(vec![]),
                None,
                Some(vec![Some(42)]),
            ])) as _,
        ),
        (
            "amount",
            Arc::new(
                Decimal128Array::from(vec![12345, -20, 0, 5])
                    .with_precision_and_scale(12, 4)
                    .unwrap(),
            ) as _,
        ),
        (
            "clock",
            Arc::new(TimestampNanosecondArray::from(vec![123456789, 0, 2, 3]).with_timezone("UTC"))
                as _,
        ),
        (
            "blob",
            Arc::new(BinaryArray::from(vec![
                Some(&b"\0\xff"[..]),
                None,
                Some(&b""[..]),
                None,
            ])) as _,
        ),
        ("rank", Arc::new(Int32Array::from(vec![1, 2, 3, 4])) as _),
    ])
    .unwrap();
    let props = WriterProperties::builder()
        .set_compression(Compression::SNAPPY)
        .set_max_row_group_row_count(Some(2))
        .set_statistics_enabled(statistics)
        .build();
    let mut writer =
        ArrowWriter::try_new(fs::File::create(path).unwrap(), batch.schema(), Some(props)).unwrap();
    if populated {
        writer.write(&batch).unwrap();
    }
    writer.close().unwrap();
}

fn rows(path: String, group: usize, offset: usize, limit: usize, columns: Vec<String>) -> RowsArgs {
    RowsArgs {
        path,
        group,
        offset,
        limit,
        columns,
    }
}

#[test]
fn reads_real_file_metadata_and_preserves_missing_statistics() {
    let temp = Temp::new();
    let path = temp.path("test.parquet");
    fixture(&path, true, EnabledStatistics::None);
    let report = inspect(FileArgs { path: path.clone() }).unwrap();
    assert_eq!(report["numRows"], "4");
    assert_eq!(report["rowGroups"].as_array().unwrap().len(), 2);
    assert_eq!(report["rowGroups"][0]["codecs"], json!(["SNAPPY"]));
    let tree = report["schema"]["children"].as_array().unwrap();
    assert!(
        tree.iter()
            .any(|node| node["name"] == "tags" && !node["children"].as_array().unwrap().is_empty())
    );
    let group = group_details(GroupArgs { path, group: 0 }).unwrap();
    assert_eq!(group["columns"][0]["stats"], Value::Null);
}

#[test]
fn previews_projected_precise_and_nested_values() {
    let temp = Temp::new();
    let path = temp.path("test.parquet");
    fixture(&path, true, EnabledStatistics::Chunk);
    let report = preview(rows(path.clone(), 0, 0, 2, Vec::new()), &Context::default()).unwrap();
    assert_eq!(report["rows"][0][0], "9007199254740993");
    assert_eq!(report["rows"][0][1], Value::Null);
    assert_eq!(report["rows"][0][2], json!([2, null]));
    assert_eq!(report["rows"][0][3], "1.2345");
    assert_eq!(
        report["rows"][0][4],
        json!({"$timestamp":"123456789","unit":"ns","timezone":"UTC"})
    );
    assert_eq!(report["rows"][0][5], json!({ "$binary": "0x00ff" }));
    assert_eq!(report["rows"][1][1], "");
    assert_eq!(report["rows"][1][2], json!([]));
    let report = preview(
        rows(path, 1, 1, 1, vec!["rank".into()]),
        &Context::default(),
    )
    .unwrap();
    assert_eq!(report, json!({ "columns": ["rank"], "rows": [[4]] }));
}

#[test]
fn exports_lossless_jsonl_and_csv_ranges() {
    let temp = Temp::new();
    let path = temp.path("test.parquet");
    fixture(&path, true, EnabledStatistics::Chunk);
    let jsonl = temp.path("selected.jsonl");
    let csv = temp.path("selected.csv");
    for (output, format) in [(jsonl.clone(), Format::Jsonl), (csv.clone(), Format::Csv)] {
        let args = ExportArgs {
            rows: rows(path.clone(), 0, 0, 2, vec!["id".into(), "text".into()]),
            output,
            format,
        };
        assert_eq!(export(args, &Context::default()).unwrap()["rows"], 2);
    }
    let text = fs::read_to_string(jsonl).unwrap();
    let first: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(first, json!({ "id": "9007199254740993", "text": null }));
    let text = fs::read_to_string(csv).unwrap();
    assert!(text.contains("\"9007199254740993\"\"\""));
    assert!(text.contains("\"null\"\r\n"));
    assert!(text.contains(",\"\"\"\"\"\"\r\n"));
}

#[test]
fn empty_and_corrupt_files_have_distinct_results() {
    let temp = Temp::new();
    let path = temp.path("empty.parquet");
    fixture(&path, false, EnabledStatistics::None);
    assert_eq!(inspect(FileArgs { path }).unwrap()["numRows"], "0");
    let path = temp.path("invalid.parquet");
    fs::write(&path, b"PAR1\xff\xff\xff\xffPAR1").unwrap();
    assert_eq!(
        inspect(FileArgs { path }).unwrap_err().code,
        "parquet.bad_footer"
    );
}

#[test]
fn validates_ranges_and_cancels_before_writing() {
    let temp = Temp::new();
    let path = temp.path("test.parquet");
    fixture(&path, true, EnabledStatistics::Chunk);
    let ctx = Context::default();
    assert_eq!(
        preview(rows(path.clone(), 0, 3, 1, vec![]), &ctx)
            .unwrap_err()
            .code,
        "parquet.bad_range"
    );
    assert_eq!(
        preview(rows(path.clone(), 0, 0, 1, vec!["missing".into()]), &ctx)
            .unwrap_err()
            .code,
        "parquet.bad_columns"
    );
    ctx.0.store(true, Ordering::Relaxed);
    let output = temp.path("cancel.jsonl");
    let args = ExportArgs {
        rows: rows(path, 0, 0, 1, vec![]),
        output: output.clone(),
        format: Format::Jsonl,
    };
    assert_eq!(export(args, &ctx).unwrap_err().code, "parquet.cancelled");
    assert!(!Path::new(&output).exists());
}

#[test]
fn manifest_matches_dispatch() {
    let plugin = ParquetInspector::default();
    let manifest = plugin.manifest();
    assert_eq!(manifest.functions.len(), FUNCTIONS.len());
    assert!(
        FUNCTIONS
            .iter()
            .all(|name| manifest.functions.contains_key(*name))
    );
    tf_plugin_api::interface::check_declared_interfaces(&plugin).unwrap();
    assert_eq!(manifest.permissions, ["fs:user-selected"]);
    for name in FUNCTIONS {
        let declaration = manifest.functions[*name].declaration();
        assert!(
            declaration
                .exposed(tf_plugin_api::interface::Channel::Cli)
                .is_some()
        );
        assert!(
            declaration
                .exposed(tf_plugin_api::interface::Channel::Agent)
                .is_some()
        );
    }
}
