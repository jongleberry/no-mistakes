use std::sync::Arc;
use axum::{Extension, Router, extract::State};

pub fn mount(State(router): State<Router>, path: &str) {
    let _ = router.route(path, handler);
}

pub async fn fetch_state(State(client): State<reqwest::Client>, url: &str) {
    let _ = client.get(url).send().await;
}

pub async fn fetch_extension(Extension(client): Extension<Arc<reqwest::Client>>, url: &str) {
    let _ = client.post(url).send().await;
}

pub async fn fetch_data(actix_web::web::Data(client): actix_web::web::Data<reqwest::Client>, url: &str) {
    let _ = client.put(url).send().await;
}

pub async fn fetch_arc(client: Arc<reqwest::Client>, url: &str) {
    let _ = client.delete(url).send().await;
}
