pub async fn probe_routes() {
    let client = reqwest::Client::new();
    let _ = client.head("/api/v1/axum-head").send().await;
    let _ = client.head("/api/v1/health").send().await;
}
