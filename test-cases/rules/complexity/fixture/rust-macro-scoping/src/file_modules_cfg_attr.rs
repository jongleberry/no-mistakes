use serde_json::json;

#[cfg_attr(feature = "alternate", path = "alternate_macros.rs")]
#[macro_use]
mod conditional;

fn json_after_conditional_path(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
