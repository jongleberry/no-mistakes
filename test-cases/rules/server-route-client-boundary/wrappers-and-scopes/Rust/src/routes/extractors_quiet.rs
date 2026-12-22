use std::sync::Arc;
use axum::{Extension, extract::State};

pub struct Cache;
pub struct CustomStore;

pub fn mount_quiet(State(store): State<CustomStore>, path: &str) {
    let _ = store.route(path, handler);
}

pub async fn cache_state(State(cache): State<Cache>, url: &str) {
    let _ = cache.get(url).send().await;
}

pub async fn cache_extension(Extension(cache): Extension<Arc<Cache>>, url: &str) {
    let _ = cache.post(url).send().await;
}

pub async fn cache_data(actix_web::web::Data(cache): actix_web::web::Data<Cache>, url: &str) {
    let _ = cache.put(url).send().await;
}

pub async fn cache_arc(cache: Arc<Cache>, url: &str) {
    let _ = cache.delete(url).send().await;
}
