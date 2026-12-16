use serde_json::json;

macro_rules! json {
    ($($tokens:tt)*) => { 0 };
}

fn shadowed(ok: bool) -> i32 {
    json!({"value": if ok { 1 } else { 2 }})
}

fn qualified(ok: bool) -> serde_json::Value {
    serde_json::json!({"value": if ok { 1 } else { 2 }})
}

mod leaked {
    #[macro_use]
    mod macros {
        macro_rules! select {
            ($($tokens:tt)*) => { 0 };
        }
    }
    use tokio::select;

    pub async fn macro_use_shadow() {
        select! { _ = first() => (), _ = second() => () }
    }
}
