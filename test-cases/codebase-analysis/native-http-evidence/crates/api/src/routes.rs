use axum::{routing::{get, post}, Router};
use actix_web::web;

fn create_order() {}
fn list_orders() {}
fn actix_health() {}

fn order_routes() -> Router {
    Router::new().route("/orders", post(create_order))
}

pub fn build_axum(dynamic_prefix: &str) -> Router {
    Router::new()
        .nest("/api/v1", order_routes())
        .route("/api/v1/axum-head", get(list_orders))
        .nest(dynamic_prefix, Router::new().route("/ignored", get(list_orders)))
}

pub fn configure_actix(cfg: &mut web::ServiceConfig) {
    cfg.service(web::scope("/api/v1").route("/health", web::get().to(actix_health)));
}

#[rocket::get("/items")]
fn rocket_items() {}

pub fn build_rocket() -> rocket::Rocket<rocket::Build> {
    rocket::build().mount("/api/v1", rocket::routes![rocket_items])
}

struct Server;

impl Server {
    fn router() -> Router {
        Router::new().route("/discarded", get(list_orders));
        let unused = Router::new().route("/unused", get(list_orders));
        let sub = Router::new().route("/local", get(list_orders));
        Router::new().nest("/prefix", sub)
    }
}

async fn start(listener: Listener) {
    axum::serve(listener, Router::new().route("/inline", get(list_orders))).await.unwrap();
}

pub fn serve() {
    actix_web::HttpServer::new(|| {
        actix_web::App::new().service(web::resource("/factory").route(web::get().to(actix_health)))
    }).run();
}
