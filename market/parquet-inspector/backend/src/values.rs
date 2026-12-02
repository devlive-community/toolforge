use std::fmt::Write;

use arrow_array::{
    Array, BinaryArray, BinaryViewArray, BooleanArray, FixedSizeBinaryArray, FixedSizeListArray,
    LargeBinaryArray, LargeListArray, LargeStringArray, ListArray, MapArray, StringArray,
    StringViewArray, StructArray, TimestampMicrosecondArray, TimestampMillisecondArray,
    TimestampNanosecondArray, TimestampSecondArray,
};
use arrow_cast::display::{ArrayFormatter, FormatOptions};
use arrow_schema::{DataType, TimeUnit};
use serde_json::{Map, Value, json};
use tf_plugin_api::{PluginError, PluginResult};

const MAX_CELL_BYTES: usize = 256 * 1024;
const MAX_NESTED_VALUES: usize = 4096;
const MAX_DEPTH: usize = 24;

fn limit_error() -> PluginError {
    PluginError::new("parquet.cell_limit")
}

fn as_array<T: 'static>(array: &dyn Array) -> PluginResult<&T> {
    array
        .as_any()
        .downcast_ref()
        .ok_or_else(|| PluginError::new("parquet.invalid_data"))
}

pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(2 + bytes.len() * 2);
    text.push_str("0x");
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub fn cell(array: &dyn Array, index: usize) -> PluginResult<Value> {
    let mut remaining = MAX_NESTED_VALUES;
    convert(array, index, 0, &mut remaining)
}

fn charge_bytes(bytes: usize, remaining: &mut usize) -> PluginResult<()> {
    let units = bytes.div_ceil(64);
    if bytes > MAX_CELL_BYTES || units > *remaining {
        return Err(limit_error());
    }
    *remaining -= units;
    Ok(())
}

fn convert(
    array: &dyn Array,
    index: usize,
    depth: usize,
    remaining: &mut usize,
) -> PluginResult<Value> {
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err(limit_error());
    }
    *remaining -= 1;
    if array.is_null(index) {
        return Ok(Value::Null);
    }
    let binary = match array.data_type() {
        DataType::Binary => Some(as_array::<BinaryArray>(array)?.value(index)),
        DataType::LargeBinary => Some(as_array::<LargeBinaryArray>(array)?.value(index)),
        DataType::BinaryView => Some(as_array::<BinaryViewArray>(array)?.value(index)),
        DataType::FixedSizeBinary(_) => Some(as_array::<FixedSizeBinaryArray>(array)?.value(index)),
        _ => None,
    };
    if let Some(bytes) = binary {
        charge_bytes(bytes.len().saturating_mul(2), remaining)?;
        return Ok(json!({ "$binary": hex(bytes) }));
    }
    let text = match array.data_type() {
        DataType::Utf8 => Some(as_array::<StringArray>(array)?.value(index)),
        DataType::LargeUtf8 => Some(as_array::<LargeStringArray>(array)?.value(index)),
        DataType::Utf8View => Some(as_array::<StringViewArray>(array)?.value(index)),
        _ => None,
    };
    if let Some(text) = text {
        charge_bytes(text.len(), remaining)?;
        return Ok(json!(text));
    }
    let nested = match array.data_type() {
        DataType::List(_) => Some(as_array::<ListArray>(array)?.value(index)),
        DataType::LargeList(_) => Some(as_array::<LargeListArray>(array)?.value(index)),
        DataType::FixedSizeList(_, _) => Some(as_array::<FixedSizeListArray>(array)?.value(index)),
        _ => None,
    };
    if let Some(values) = nested {
        return list(values.as_ref(), depth, remaining);
    }
    match array.data_type() {
        DataType::Boolean => Ok(json!(as_array::<BooleanArray>(array)?.value(index))),
        DataType::Timestamp(unit, timezone) => {
            let (value, unit) = match unit {
                TimeUnit::Second => (as_array::<TimestampSecondArray>(array)?.value(index), "s"),
                TimeUnit::Millisecond => (
                    as_array::<TimestampMillisecondArray>(array)?.value(index),
                    "ms",
                ),
                TimeUnit::Microsecond => (
                    as_array::<TimestampMicrosecondArray>(array)?.value(index),
                    "us",
                ),
                TimeUnit::Nanosecond => (
                    as_array::<TimestampNanosecondArray>(array)?.value(index),
                    "ns",
                ),
            };
            Ok(
                json!({ "$timestamp": value.to_string(), "unit": unit, "timezone": timezone.as_deref() }),
            )
        }
        DataType::Struct(fields) => {
            let value = as_array::<StructArray>(array)?;
            let mut object = Map::new();
            for (field, child) in fields.iter().zip(value.columns()) {
                object.insert(
                    field.name().clone(),
                    convert(child.as_ref(), index, depth + 1, remaining)?,
                );
            }
            Ok(Value::Object(object))
        }
        DataType::Map(_, _) => list(&as_array::<MapArray>(array)?.value(index), depth, remaining),
        _ => {
            let fmt = ArrayFormatter::try_new(array, &FormatOptions::default()).map_err(|err| {
                PluginError::new("parquet.invalid_data").with("detail", err.to_string())
            })?;
            let text = fmt.value(index).to_string();
            match array.data_type() {
                DataType::Int8
                | DataType::Int16
                | DataType::Int32
                | DataType::UInt8
                | DataType::UInt16
                | DataType::UInt32
                | DataType::Float16
                | DataType::Float32
                | DataType::Float64 => {
                    // JSON has no NaN or Inf; retain those explicitly as strings.
                    Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
                }
                // Use strings for 64-bit values, decimals and temporal types.
                _ => Ok(Value::String(text)),
            }
        }
    }
}

fn list(values: &dyn Array, depth: usize, remaining: &mut usize) -> PluginResult<Value> {
    if values.len() > *remaining {
        return Err(limit_error());
    }
    let mut list = Vec::with_capacity(values.len());
    for index in 0..values.len() {
        list.push(convert(values, index, depth + 1, remaining)?);
    }
    Ok(Value::Array(list))
}
