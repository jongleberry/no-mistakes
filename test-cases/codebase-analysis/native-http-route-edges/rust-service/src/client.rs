pub async fn call_ts_backend() {
    let client = reqwest::Client::new();
    let _ = client.get("/api/ts-items/42").send().await;
}
