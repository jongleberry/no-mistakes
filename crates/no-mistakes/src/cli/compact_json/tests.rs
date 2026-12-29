use super::{
    encode_compact_json_value, to_compact_json_string, write_compact_json, COMPACT_JSON_VERSION,
};
use serde_json::{json, Map, Value};

fn decode_compact_json(mut value: Value) -> Value {
    let Some(map) = value.as_object_mut() else {
        return value;
    };
    assert_eq!(
        map.remove("compactVersion"),
        Some(json!(COMPACT_JSON_VERSION))
    );

    if let Some(groups) = map.get("literals").and_then(Value::as_array) {
        if groups.iter().all(|g| g.get("items").is_some()) {
            let mut rows = Vec::new();
            for group in groups {
                let file = group["file"].clone();
                for item in group["items"].as_array().unwrap() {
                    rows.push(json!({
                        "file": file.clone(),
                        "line": item["line"].clone(),
                        "value": item["value"].clone(),
                    }));
                }
            }
            map.insert("literals".to_string(), Value::Array(rows));
        }
    }

    if let (Some(nodes), Some(edges)) = (
        map.get("nodes").and_then(Value::as_array).cloned(),
        map.get_mut("edges").and_then(Value::as_array_mut),
    ) {
        for edge in edges {
            if let Some(obj) = edge.as_object_mut() {
                if let Some(from) = obj.get("from").and_then(Value::as_u64) {
                    obj.insert("from".to_string(), nodes[from as usize]["id"].clone());
                }
                if let Some(to) = obj.get("to").and_then(Value::as_u64) {
                    obj.insert("to".to_string(), nodes[to as usize]["id"].clone());
                }
            }
        }
    }

    if map.get("allResolve").is_some_and(Value::is_boolean) {
        if map.get("results").is_some_and(Value::is_array) {
            map.entry("unresolvedFiles".to_string())
                .or_insert_with(|| json!([]));
            for item in map.get_mut("results").unwrap().as_array_mut().unwrap() {
                decode_resolve_check(item.as_object_mut().unwrap());
            }
        } else if map.get("imports").is_some_and(Value::is_array) {
            decode_resolve_check(map);
        }
    }

    if let Some(Value::Object(messages)) = map.remove("messages") {
        if let Some(warnings) = map.get_mut("warnings").and_then(Value::as_array_mut) {
            for warning in warnings {
                let obj = warning.as_object_mut().unwrap();
                if !obj.contains_key("message") {
                    let kind = obj["type"].as_str().unwrap();
                    let file = obj["file"].as_str().unwrap();
                    let line = obj.get("line").and_then(Value::as_u64);
                    let template = messages[kind].as_str().unwrap();
                    let expanded = super::warnings::expand_warning_template(template, file, line);
                    obj.insert("message".to_string(), Value::String(expanded));
                }
            }
        }
    }

    value
}

fn decode_resolve_check(obj: &mut Map<String, Value>) {
    if let Some(imports) = obj.get_mut("imports").and_then(Value::as_array_mut) {
        for row in imports {
            row.as_object_mut()
                .unwrap()
                .entry("computed".to_string())
                .or_insert(json!(false));
        }
    }
    obj.entry("unresolved".to_string())
        .or_insert_with(|| json!([]));
}

#[test]
fn string_literals_groups_consecutive_runs_losslessly() {
    let input = json!({
        "literals": [
            { "file": "a.mjs", "line": 1, "value": "x" },
            { "file": "a.mjs", "line": 2, "value": "y" },
            { "file": "b.mjs", "line": 1, "value": "z" },
            { "file": "a.mjs", "line": 5, "value": "w" }
        ],
        "partial": false,
        "incompleteFiles": []
    });
    let compact = encode_compact_json_value(input.clone());
    assert_eq!(compact["compactVersion"], 1);
    assert_eq!(compact["literals"].as_array().unwrap().len(), 3);
    assert_eq!(compact["literals"][0]["file"], "a.mjs");
    assert_eq!(compact["literals"][0]["items"].as_array().unwrap().len(), 2);
    assert_eq!(compact["literals"][2]["file"], "a.mjs");
    assert_eq!(decode_compact_json(compact), input);
}

#[test]
fn flow_encodes_zero_based_node_indices_losslessly() {
    let input = json!({
        "root": "/repo",
        "target": "c.mjs",
        "nodes": [
            { "id": "c.mjs", "kind": "file", "depth": 0, "file": "c.mjs" },
            { "id": "a.mjs", "kind": "file", "depth": 1, "file": "a.mjs" }
        ],
        "edges": [
            { "from": "c.mjs", "to": "a.mjs", "kind": "import" }
        ]
    });
    let compact = encode_compact_json_value(input.clone());
    assert_eq!(compact["compactVersion"], 1);
    assert_eq!(compact["edges"][0]["from"], 0);
    assert_eq!(compact["edges"][0]["to"], 1);
    assert_eq!(decode_compact_json(compact), input);
}

#[test]
fn resolve_check_single_and_batch_omit_defaults_losslessly() {
    let single = json!({
        "file": "c.mjs",
        "allResolve": true,
        "imports": [
            { "specifier": "./a.mjs", "kind": "static", "status": "resolved", "resolved": "a.mjs", "computed": false },
            { "specifier": "dyn", "kind": "dynamic", "status": "unresolved", "computed": true }
        ],
        "unresolved": []
    });
    let compact_single = encode_compact_json_value(single.clone());
    assert_eq!(compact_single["compactVersion"], 1);
    assert!(compact_single["imports"][0].get("computed").is_none());
    assert_eq!(compact_single["imports"][1]["computed"], true);
    assert!(compact_single.get("unresolved").is_none());
    assert_eq!(decode_compact_json(compact_single), single);

    let batch = json!({
        "allResolve": true,
        "unresolvedFiles": [],
        "results": [single.clone()]
    });
    let compact_batch = encode_compact_json_value(batch.clone());
    assert!(compact_batch.get("unresolvedFiles").is_none());
    assert!(compact_batch["results"][0].get("unresolved").is_none());
    assert_eq!(decode_compact_json(compact_batch), batch);
}

#[test]
fn warnings_dictionary_deduplicates_templates_and_keeps_nonstandard_verbatim() {
    let input = json!({
        "warnings": [
            {
                "type": "dynamic-resource-path",
                "file": "a.test.mjs",
                "line": 5,
                "message": "Dynamic filesystem resource path in `a.test.mjs` at line 5 cannot be resolved statically."
            },
            {
                "type": "dynamic-resource-path",
                "file": "b.test.mjs",
                "line": 9,
                "message": "Dynamic filesystem resource path in `b.test.mjs` at line 9 cannot be resolved statically."
            },
            {
                "type": "dynamic-resource-path",
                "file": "special.test.mjs",
                "line": 1,
                "message": "Custom nonstandard warning message."
            },
            {
                "type": "single-warning",
                "file": "c.test.mjs",
                "message": "Only one warning of this type."
            },
            {
                "type": "literal-placeholder",
                "file": "d.test.mjs",
                "message": "Contains {file} literally"
            },
            {
                "type": "literal-placeholder",
                "file": "e.test.mjs",
                "message": "Contains {file} literally"
            }
        ]
    });
    let compact = encode_compact_json_value(input.clone());
    assert_eq!(compact["compactVersion"], 1);
    assert_eq!(
        compact["messages"]["dynamic-resource-path"],
        "Dynamic filesystem resource path in `{file}` at line {line} cannot be resolved statically."
    );
    assert!(compact["messages"].get("single-warning").is_none());
    assert!(compact["messages"].get("literal-placeholder").is_none());
    assert!(compact["warnings"][0].get("message").is_none());
    assert!(compact["warnings"][1].get("message").is_none());
    assert_eq!(
        compact["warnings"][2]["message"],
        "Custom nonstandard warning message."
    );
    assert_eq!(decode_compact_json(compact), input);
}

#[test]
fn writers_emit_compact_json_with_version_and_trailing_newline() {
    let payload = json!({ "literals": [], "partial": false, "incompleteFiles": [] });
    let text = to_compact_json_string(&payload).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["compactVersion"], 1);

    let mut buf = Vec::new();
    write_compact_json(&mut buf, &payload).unwrap();
    assert!(buf.ends_with(b"\n"));
    let written: Value = serde_json::from_slice(&buf).unwrap();
    assert_eq!(written, parsed);
}
