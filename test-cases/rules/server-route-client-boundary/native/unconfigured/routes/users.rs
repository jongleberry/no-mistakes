use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new().route("/api/unconfigured", get(handler))
}

async fn handler() {}
