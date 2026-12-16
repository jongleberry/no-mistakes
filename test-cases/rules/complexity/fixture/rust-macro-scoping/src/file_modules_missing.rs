use serde_json::json;

fn json_before_missing(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

#[macro_use]
mod missing;

fn json_after_unreadable_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
