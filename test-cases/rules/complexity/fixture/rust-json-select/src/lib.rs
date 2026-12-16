fn render(ok: bool) -> serde_json::Value {
    serde_json::json!({"value": if ok { 1 } else { 2 }})
}
async fn wait() {
    tokio::select! { _ = first() => (), _ = second() => () }
}
