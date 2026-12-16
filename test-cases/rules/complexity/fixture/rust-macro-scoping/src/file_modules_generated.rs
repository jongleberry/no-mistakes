use serde_json::json;

#[macro_use]
mod generated;

fn json_after_generated_macro(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
