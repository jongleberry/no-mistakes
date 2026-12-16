use serde_json::json;

#[path = "elsewhere.rs"]
#[macro_use]
mod renamed;

fn json_after_path_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
