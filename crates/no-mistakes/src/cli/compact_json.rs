use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{self, Write};

mod warnings;
use warnings::compact_warnings;
#[cfg(test)]
use warnings::expand_warning_template;

/// Schema version stamped onto every opt-in compact JSON payload.
pub const COMPACT_JSON_VERSION: u32 = 1;

/// Transform an already-serialized JSON report value into compact JSON v1.
pub fn encode_compact_json_value(mut value: Value) -> Value {
    let Some(map) = value.as_object_mut() else {
        return value;
    };
    map.insert("compactVersion".to_string(), json!(COMPACT_JSON_VERSION));
    compact_string_literals(map);
    compact_flow(map);
    compact_resolve_check_root(map);
    compact_warnings(map);
    value
}

/// Serialize a value as compact JSON v1 string without a trailing newline.
pub fn to_compact_json_string<T: Serialize + ?Sized>(value: &T) -> serde_json::Result<String> {
    let encoded = encode_compact_json_value(serde_json::to_value(value)?);
    serde_json::to_string(&encoded)
}

/// Write a value as compact JSON v1 followed by a trailing newline.
pub fn write_compact_json<W: Write>(
    out: &mut W,
    value: &(impl Serialize + ?Sized),
) -> serde_json::Result<()> {
    let encoded = encode_compact_json_value(serde_json::to_value(value)?);
    serde_json::to_writer(&mut *out, &encoded)?;
    out.write_all(b"\n").map_err(serde_json::Error::io)
}

/// Serialize compact JSON v1 to locked stdout with a trailing newline.
pub fn print_compact_json<T: Serialize + ?Sized>(value: &T) {
    let stdout = io::stdout();
    write_compact_json(&mut stdout.lock(), value)
        .expect("serialization of compact JSON Rust structs never fails");
}

fn compact_string_literals(map: &mut Map<String, Value>) {
    let Some(rows) = map.get("literals").and_then(Value::as_array) else {
        return;
    };
    if rows.is_empty() || !rows.iter().all(is_flat_literal_row) {
        return;
    }
    let mut groups: Vec<Value> = Vec::new();
    let mut current_file: Option<String> = None;
    let mut current_items: Vec<Value> = Vec::new();
    for row in rows {
        let obj = row.as_object().expect("checked object");
        let file = obj["file"].as_str().expect("checked string").to_string();
        let item = json!({
            "line": obj["line"].clone(),
            "value": obj["value"].clone(),
        });
        if current_file.as_deref() == Some(file.as_str()) {
            current_items.push(item);
        } else {
            if let Some(prev) = current_file.replace(file) {
                groups.push(json!({ "file": prev, "items": std::mem::take(&mut current_items) }));
            }
            current_items.push(item);
        }
    }
    if let Some(last) = current_file {
        groups.push(json!({ "file": last, "items": current_items }));
    }
    map.insert("literals".to_string(), Value::Array(groups));
}

fn is_flat_literal_row(value: &Value) -> bool {
    let Some(obj) = value.as_object() else {
        return false;
    };
    obj.len() == 3
        && obj.get("file").is_some_and(Value::is_string)
        && obj.get("line").is_some_and(Value::is_number)
        && obj.get("value").is_some_and(Value::is_string)
}

fn compact_flow(map: &mut Map<String, Value>) {
    let Some(nodes) = map.get("nodes").and_then(Value::as_array) else {
        return;
    };
    let Some(edges) = map.get("edges").and_then(Value::as_array) else {
        return;
    };
    let mut indices = HashMap::with_capacity(nodes.len());
    for (idx, node) in nodes.iter().enumerate() {
        let Some(id) = node.get("id").and_then(Value::as_str) else {
            return;
        };
        indices.entry(id.to_string()).or_insert(idx);
    }
    let mut compacted = Vec::with_capacity(edges.len());
    for edge in edges {
        let Some(obj) = edge.as_object() else {
            return;
        };
        let (Some(from), Some(to), Some(kind)) = (
            obj.get("from").and_then(Value::as_str),
            obj.get("to").and_then(Value::as_str),
            obj.get("kind").and_then(Value::as_str),
        ) else {
            return;
        };
        let (Some(&from_idx), Some(&to_idx)) = (indices.get(from), indices.get(to)) else {
            return;
        };
        compacted.push(json!({ "from": from_idx, "to": to_idx, "kind": kind }));
    }
    map.insert("edges".to_string(), Value::Array(compacted));
}

fn compact_resolve_check_root(map: &mut Map<String, Value>) {
    if !map.get("allResolve").is_some_and(Value::is_boolean) {
        return;
    }
    if map.get("results").is_some_and(Value::is_array) {
        if map
            .get("unresolvedFiles")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            map.remove("unresolvedFiles");
        }
        if let Some(results) = map.get_mut("results").and_then(Value::as_array_mut) {
            for item in results {
                if let Some(obj) = item.as_object_mut() {
                    compact_resolve_check_obj(obj);
                }
            }
        }
    } else if map.get("imports").is_some_and(Value::is_array) {
        compact_resolve_check_obj(map);
    }
}

fn compact_resolve_check_obj(obj: &mut Map<String, Value>) {
    if let Some(imports) = obj.get_mut("imports").and_then(Value::as_array_mut) {
        for row in imports {
            if let Some(row_obj) = row.as_object_mut() {
                let is_import_row = row_obj.contains_key("specifier")
                    && row_obj.contains_key("kind")
                    && row_obj.contains_key("status");
                if is_import_row && row_obj.get("computed").and_then(Value::as_bool) == Some(false)
                {
                    row_obj.remove("computed");
                }
            }
        }
    }
    if obj.get("allResolve").is_some_and(Value::is_boolean)
        && obj
            .get("unresolved")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        obj.remove("unresolved");
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
