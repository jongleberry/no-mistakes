use axum::{routing::post, Router};

pub fn post_router() -> Router {
    Router::new().route("/api/rust-users/{id}", post(create_user))
}

async fn create_user() {}
