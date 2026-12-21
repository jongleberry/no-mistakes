use axum::{routing::get, Router};

pub fn router() -> Router {
    Router::new().route("/api/rust-users/{id}", get(get_user))
}

async fn get_user() {}

#[rocket::get("/api/rocket-items/<id>")]
pub fn rocket_item(id: &str) -> &str {
    id
}
