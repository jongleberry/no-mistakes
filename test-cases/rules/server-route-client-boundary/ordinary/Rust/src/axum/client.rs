use reqwest::Client;
async fn call(url: &str) {
    let _ = pool().get(url).header("accept", "text/plain").send().await;
}
