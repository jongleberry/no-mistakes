use axum::{Router, routing::get, extract::Query, http::HeaderMap};
use std::collections::HashMap;
use reqwest::Client;

fn router() -> Router {
    Router::new()
        .route("/items", get(list).post(create))
        .route("/items/{id}", get(show).put(update).delete(remove))
        .route("/status", get(status).head(probe))
}
struct State { items: Vec<String>, cache: Cache }
impl State {
    fn read(&self, Query(params): Query<HashMap<String, String>>, headers: HeaderMap) {
        let mut labels = HashMap::new();
        labels.insert("path", "/items");
        let _ = labels.get("path");
        let _ = params.get("id");
        let _ = params.get("limit");
        let _ = headers.get("authorization");
        let _ = headers.get("accept");
        let _ = self.items.get(0);
        let _ = self.cache.get("items");
        let _ = self.cache.delete("stale");
        let _ = std::env::var("PORT");
        let _ = std::env::var("HOST");
        let _ = self.items.first();
        let _ = self.items.len();
        let _ = params.contains_key("page");
        let _ = repository().get("id");
        let _ = repository().delete("old");
    }
}
