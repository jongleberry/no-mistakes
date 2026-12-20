use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new().route("/api/users/{id}", get(list_users))
}

async fn list_users() {}
