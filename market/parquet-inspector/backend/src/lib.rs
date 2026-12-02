//! Offline inspection and bounded preview of one local Parquet file.
mod file;
mod values;

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

use arrow_schema::Fields;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::file::reader::Length;
use parquet::file::statistics::Statistics;
use parquet::schema::types::Type;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, TaskContext, ToolPlugin, parse_args, unknown_function,
};
use tf_plugin_guest::net;

use file::Source;

const MANIFEST: &str = include_str!("../../manifest.json");
const GROUP_BYTES: i64 = 64 * 1024 * 1024;
const OUTPUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_PAGE_ROWS: usize = 100;
const MAX_EXPORT_ROWS: usize = 1000;
const MAX_GROUPS: usize = 4096;
const MAX_COLUMNS: usize = 256;
const BATCH_ROWS: usize = 16;

#[cfg(test)]
const FUNCTIONS: &[&str] = &["inspect", "group", "rows", "export"];

pub struct ParquetInspector {
    manifest: Manifest,
}

impl Default for ParquetInspector {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for ParquetInspector {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "inspect" => inspect(parse_args(args)?),
            "group" => group_details(parse_args(args)?),
            _ => Err(unknown_function(function)),
        }
    }

    fn run_task(&self, function: &str, args: Value, ctx: &dyn TaskContext) -> PluginResult<Value> {
        match function {
            "rows" => preview(parse_args(args)?, ctx),
            "export" => export(parse_args(args)?, ctx),
            _ => self.call(function, args),
        }
    }
}

tf_plugin_guest::export_plugin!(ParquetInspector);

#[derive(Deserialize)]
struct FileArgs {
    path: String,
}

#[derive(Deserialize)]
struct GroupArgs {
    path: String,
    group: usize,
}

#[derive(Deserialize)]
struct RowsArgs {
    path: String,
    group: usize,
    #[serde(default)]
    offset: usize,
    limit: usize,
    #[serde(default)]
    columns: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    Jsonl,
    Csv,
}

#[derive(Deserialize)]
struct ExportArgs {
    #[serde(flatten)]
    rows: RowsArgs,
    output: String,
    format: Format,
}

fn invalid(error: impl std::fmt::Display) -> PluginError {
    PluginError::new("parquet.invalid_data").with("detail", error.to_string())
}

fn open(path: String) -> PluginResult<ParquetRecordBatchReaderBuilder<Source>> {
    open_source(Source::open(path)?)
}

fn open_source(source: Source) -> PluginResult<ParquetRecordBatchReaderBuilder<Source>> {
    let reader = ParquetRecordBatchReaderBuilder::try_new(source).map_err(invalid)?;
    let schema = reader.parquet_schema();
    if reader.metadata().num_row_groups() > MAX_GROUPS || schema.num_columns() > MAX_COLUMNS {
        return Err(PluginError::new("parquet.metadata_limit"));
    }
    Ok(reader)
}

fn schema_node(node: &Type, depth: usize) -> PluginResult<Value> {
    if depth > 24 {
        return Err(PluginError::new("parquet.metadata_limit"));
    }
    let basic = node.get_basic_info();
    let mut children = Vec::new();
    if !node.is_primitive() {
        for field in node.get_fields() {
            children.push(schema_node(field, depth + 1)?);
        }
    }
    let logical = basic.logical_type_ref().map(|kind| format!("{kind:?}"));
    let converted = basic.converted_type();
    Ok(json!({
        "name": node.name(),
        "physical": node.is_primitive().then(|| node.get_physical_type().to_string()),
        "logical": logical.or_else(|| (converted != parquet::basic::ConvertedType::NONE).then(|| converted.to_string())),
        "repetition": basic.has_repetition().then(|| basic.repetition().to_string()),
        "children": children
    }))
}

fn inspect(args: FileArgs) -> PluginResult<Value> {
    let source = Source::open(args.path)?;
    let size = source.len();
    let footer_length = source.footer_length;
    let reader = open_source(source)?;
    let metadata = reader.metadata();
    let file = metadata.file_metadata();
    let schema = schema_node(reader.parquet_schema().root_schema(), 0)?;
    let groups: Vec<_> = metadata
        .row_groups()
        .iter()
        .map(|group| {
            let mut codecs: Vec<_> = group
                .columns()
                .iter()
                .map(|column| column.compression_codec().to_string())
                .collect();
            codecs.sort_unstable();
            codecs.dedup();
            json!({
                "rows": group.num_rows().to_string(),
                "compressed": group.compressed_size(),
                "uncompressed": group.total_byte_size(),
                "codecs": codecs,
            })
        })
        .collect();
    let key_value: Vec<_> = file
        .key_value_metadata()
        .into_iter()
        .flatten()
        .map(|entry| json!({ "key": entry.key, "value": entry.value }))
        .collect();
    let output = json!({
        "version": file.version(),
        "numRows": file.num_rows().to_string(),
        "createdBy": file.created_by(),
        "fileSize": size,
        "footerLength": footer_length,
        "schema": schema,
        "rowGroups": groups,
        "keyValue": key_value,
    });
    check_size(&output)?;
    Ok(output)
}

fn stats(stats: &Statistics) -> Value {
    macro_rules! endpoints {
        ($typed:expr) => {
            (
                $typed.min_opt().map(ToString::to_string),
                $typed.max_opt().map(ToString::to_string),
            )
        };
    }
    let (min, max) = match stats {
        Statistics::Boolean(s) => endpoints!(s),
        Statistics::Int32(s) => endpoints!(s),
        Statistics::Int64(s) => endpoints!(s),
        Statistics::Float(s) => endpoints!(s),
        Statistics::Double(s) => endpoints!(s),
        _ => (
            stats.min_bytes_opt().map(values::hex),
            stats.max_bytes_opt().map(values::hex),
        ),
    };
    json!({
        "min": min, "max": max, "nullCount": stats.null_count_opt().map(|n| n.to_string()),
        "distinctCount": stats.distinct_count_opt().map(|n| n.to_string()),
        "minExact": stats.min_is_exact(), "maxExact": stats.max_is_exact()
    })
}

fn group_details(args: GroupArgs) -> PluginResult<Value> {
    let reader = open(args.path)?;
    let group = reader
        .metadata()
        .row_groups()
        .get(args.group)
        .ok_or_else(|| PluginError::new("parquet.bad_range"))?;
    let columns: Vec<_> = group.columns().iter().map(|column| {
        json!({
            "path": column.column_path().parts(),
            "codec": column.compression_codec().to_string(),
            "encodings": column.encodings().map(|encoding| encoding.to_string()).collect::<Vec<_>>(),
            "values": column.num_values().to_string(),
            "compressed": column.compressed_size(),
            "uncompressed": column.uncompressed_size(),
            "stats": column.statistics().map(stats)
        })
    }).collect();
    let output = json!({ "columns": columns });
    check_size(&output)?;
    Ok(output)
}

fn projection(fields: &Fields, requested: &[String]) -> PluginResult<Vec<usize>> {
    let mut names = HashSet::new();
    let mut indices = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        if !names.insert(field.name()) {
            return Err(PluginError::new("parquet.duplicate_columns"));
        }
        if requested.is_empty() || requested.contains(field.name()) {
            indices.push(index);
        }
    }
    if !requested.is_empty() && indices.len() != requested.len() {
        return Err(PluginError::new("parquet.bad_columns"));
    }
    Ok(indices)
}

fn ensure_active(ctx: &dyn TaskContext) -> PluginResult<()> {
    if ctx.is_cancelled() {
        Err(PluginError::new("parquet.cancelled"))
    } else {
        Ok(())
    }
}

fn check_size(value: &Value) -> PluginResult<()> {
    let mut buffer = LimitedBuffer::default();
    serde_json::to_writer(&mut buffer, value).map_err(|_| PluginError::new("parquet.output_limit"))
}

#[derive(Default)]
struct LimitedBuffer(Vec<u8>);

impl Write for LimitedBuffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if data.len() > OUTPUT_BYTES - self.0.len() {
            return Err(std::io::Error::other("Parquet output exceeds limit"));
        }
        self.0.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn read_rows(
    args: RowsArgs,
    max_rows: usize,
    ctx: &dyn TaskContext,
    header: impl FnOnce(&[String]) -> PluginResult<()>,
    mut row_sink: impl FnMut(&[String], Vec<Value>) -> PluginResult<()>,
) -> PluginResult<usize> {
    ensure_active(ctx)?;
    if args.limit == 0 || args.limit > max_rows {
        return Err(PluginError::new("parquet.bad_range"));
    }
    let reader = open(args.path)?;
    let group = reader
        .metadata()
        .row_groups()
        .get(args.group)
        .ok_or_else(|| PluginError::new("parquet.bad_range"))?;
    let count =
        usize::try_from(group.num_rows()).map_err(|_| PluginError::new("parquet.bad_range"))?;
    if args.offset > count {
        return Err(PluginError::new("parquet.bad_range"));
    }
    let fields = reader.schema().fields();
    let selected = projection(fields, &args.columns)?;
    let names: Vec<_> = selected.iter().map(|&i| fields[i].name().clone()).collect();
    header(&names)?;
    if args.offset == count {
        return Ok(0);
    }
    let mask = ProjectionMask::roots(reader.parquet_schema(), selected);
    let mut bytes = 0i64;
    for (index, column) in group.columns().iter().enumerate() {
        if !mask.leaf_included(index) {
            continue;
        }
        let size = column.uncompressed_size();
        if size < 0 || size > GROUP_BYTES - bytes {
            return Err(PluginError::new("parquet.group_limit"));
        }
        bytes += size;
        let codec = column.compression_codec().to_string();
        if !matches!(
            codec.as_str(),
            "UNCOMPRESSED" | "SNAPPY" | "GZIP" | "BROTLI" | "LZ4" | "LZ4_RAW"
        ) {
            return Err(PluginError::new("parquet.unsupported_codec").with("codec", codec));
        }
    }
    let batches = reader
        .with_row_groups(vec![args.group])
        .with_projection(mask)
        .with_offset(args.offset)
        .with_limit(args.limit)
        .with_batch_size(BATCH_ROWS)
        .build()
        .map_err(invalid)?;
    let total = args.limit.min(count - args.offset);
    let mut done = 0;
    for batch in batches {
        ensure_active(ctx)?;
        let batch = batch.map_err(invalid)?;
        for index in 0..batch.num_rows() {
            ensure_active(ctx)?;
            let values = batch
                .columns()
                .iter()
                .map(|column| values::cell(column.as_ref(), index))
                .collect::<PluginResult<Vec<_>>>()?;
            row_sink(&names, values)?;
            done += 1;
        }
        ctx.progress(done as u64, total as u64);
    }
    if done != total {
        return Err(PluginError::new("parquet.truncated"));
    }
    Ok(done)
}

fn preview(args: RowsArgs, ctx: &dyn TaskContext) -> PluginResult<Value> {
    let mut columns = Vec::new();
    let mut rows = Vec::new();
    let mut size = LimitedBuffer::default();
    read_rows(
        args,
        MAX_PAGE_ROWS,
        ctx,
        |names| {
            columns = names.to_vec();
            Ok(())
        },
        |_, row| {
            serde_json::to_writer(&mut size, &row)
                .map_err(|_| PluginError::new("parquet.output_limit"))?;
            rows.push(row);
            Ok(())
        },
    )?;
    Ok(json!({ "columns": columns, "rows": rows }))
}

fn csv_line(
    buffer: &mut LimitedBuffer,
    values: impl IntoIterator<Item = String>,
) -> std::io::Result<()> {
    for (index, value) in values.into_iter().enumerate() {
        if index > 0 {
            buffer.write_all(b",")?;
        }
        buffer.write_all(b"\"")?;
        for (i, part) in value.split('"').enumerate() {
            if i > 0 {
                buffer.write_all(b"\"\"")?;
            }
            buffer.write_all(part.as_bytes())?;
        }
        buffer.write_all(b"\"")?;
    }
    buffer.write_all(b"\r\n")
}

fn export(args: ExportArgs, ctx: &dyn TaskContext) -> PluginResult<Value> {
    let extension = match args.format {
        Format::Jsonl => "jsonl",
        Format::Csv => "csv",
    };
    if Path::new(&args.output)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_none_or(|ext| !ext.eq_ignore_ascii_case(extension))
        || Path::new(&args.rows.path) == Path::new(&args.output)
    {
        return Err(PluginError::new("parquet.bad_output"));
    }
    let mut header = LimitedBuffer::default();
    let mut output = LimitedBuffer::default();
    let limit_error = |_| PluginError::new("parquet.output_limit");
    let written = read_rows(
        args.rows,
        MAX_EXPORT_ROWS,
        ctx,
        |names| {
            if matches!(args.format, Format::Csv) {
                csv_line(&mut header, names.iter().cloned()).map_err(limit_error)?;
            }
            Ok(())
        },
        |names, row| {
            match args.format {
                Format::Jsonl => {
                    let object: Map<_, _> = names.iter().cloned().zip(row).collect();
                    serde_json::to_writer(&mut output, &object)
                        .map_err(|_| PluginError::new("parquet.output_limit"))?;
                    output.write_all(b"\n").map_err(limit_error)?;
                }
                Format::Csv => {
                    // Every cell is JSON text to retain NULL, empty strings and nested values.
                    csv_line(&mut output, row.into_iter().map(|value| value.to_string()))
                        .map_err(limit_error)?;
                }
            }
            Ok(())
        },
    )?;
    ensure_active(ctx)?;
    header.write_all(&output.0).map_err(limit_error)?;
    net::write_file(&args.output, &header.0)?;
    Ok(json!({ "path": args.output, "rows": written }))
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
