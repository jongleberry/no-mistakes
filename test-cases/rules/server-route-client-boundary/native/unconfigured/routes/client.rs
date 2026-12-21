pub async fn fetch_unconfigured() {
    let _ = reqwest::get("/api/unconfigured").await;
}
