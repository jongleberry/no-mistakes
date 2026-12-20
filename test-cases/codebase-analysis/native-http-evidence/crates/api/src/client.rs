pub async fn call_orders() {
    let client = reqwest::Client::new();
    let _ = client.get("/api/v1/health").send().await;
    let _ = client.post("/api/v1/orders").send().await;
    let _ = client.delete("/api/v1/orders").send().await;
    let _ = client.get("https://example.invalid/api/v1/items").send().await;
}
