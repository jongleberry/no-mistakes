pub async fn fetch_mixed(url: &str) {
    let client = reqwest::Client::new();
    let _ = client.post(url).send().await;
}
