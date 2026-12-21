pub async fn fetch_outside_routes() {
    let _ = reqwest::get("/api/users").await;
}
