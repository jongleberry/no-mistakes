pub async fn fetch_suppressed() {
    // no-mistakes-disable-next-line server-route-client-boundary
    let _ = reqwest::get("/api/users").await;
}
