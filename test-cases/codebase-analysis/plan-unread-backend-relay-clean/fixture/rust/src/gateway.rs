async fn proxy() {
    let _ = reqwest::get("/api/ledger").await;
}

pub fn mount() -> Router {
    Router::new().route("/api/gateway", get(proxy))
}
