macro_rules! json {
    ($($tokens:tt)*) => { 0 };
}

fn unrelated(flag: bool) -> i32 {
    json!(flag => flag)
}

fn malformed() -> serde_json::Value {
    serde_json::json!({"key": })
}

fn unknown_select() {
    tokio::select! { => }
}
