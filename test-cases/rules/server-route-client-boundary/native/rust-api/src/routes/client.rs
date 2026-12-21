use reqwest::Client;

pub async fn fetch_user(client: &Client, id: &str) {
    let url = format!("/api/users/{id}");
    let _ = client.get(&url).send().await;
    let _ = reqwest::get("/api/users").await;
}
