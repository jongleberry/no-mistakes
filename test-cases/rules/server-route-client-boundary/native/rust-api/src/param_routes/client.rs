pub async fn call_items() {
    let _ = reqwest::get("/api/items").await;
}
