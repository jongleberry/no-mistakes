use serde_json::json;

fn json_before_outer(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

#[macro_use]
mod outer;

fn json_after_nested_file_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
