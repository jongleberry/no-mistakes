use serde_json::json;

fn json_before_inline_path_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

#[path = "elsewhere"]
#[macro_use]
mod relocated {
    macro_rules! unrelated {
        ($($tokens:tt)*) => { 0 };
    }
}

fn json_after_inline_path_module(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}
