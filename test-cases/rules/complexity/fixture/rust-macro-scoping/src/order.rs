use serde_json::json;

fn before_declaration(ok: bool) -> serde_json::Value {
    json!({"value": if ok { 1 } else { 2 }})
}

fn block_call_before_local_macro(ok: bool) -> serde_json::Value {
    let early = json!({"value": if ok { 1 } else { 2 }});
    macro_rules! json {
        ($($tokens:tt)*) => { 0 };
    }
    early
}

fn block_call_after_local_macro(ok: bool) -> i32 {
    macro_rules! json {
        ($($tokens:tt)*) => { 0 };
    }
    json!({"value": if ok { 1 } else { 2 }})
}

macro_rules! json {
    ($($tokens:tt)*) => { 0 };
}

fn after_declaration(ok: bool) -> i32 {
    json!({"value": if ok { 1 } else { 2 }})
}
