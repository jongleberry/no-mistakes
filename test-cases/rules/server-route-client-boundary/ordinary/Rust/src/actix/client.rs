use reqwest::Client as Http;
async fn call(url: &str) {
    let _ = pool().post(url).send().await;
    let client: Http = reqwest::Client::new();
    let _ = client.get(url);
}
