// no-mistakes-disable-file server-route-client-boundary
pub async fn fetch_file_suppressed() {
    let _ = reqwest::get("/api/users").await;
}
