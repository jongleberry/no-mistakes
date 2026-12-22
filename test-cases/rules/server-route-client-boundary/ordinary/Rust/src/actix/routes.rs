use actix_web::{web, App, HttpRequest};
use reqwest::Client;
use std::collections::HashMap;

fn app() {
    App::new().service(web::resource("/items").route(web::get().to(list)).route(web::post().to(create)))
        .service(web::scope("/v1").route("/item", web::delete().to(remove)));
}
fn list(req: HttpRequest, web::Query(params): web::Query<HashMap<String, String>>) {
    let _ = req.match_info().get("id");
    let _ = req.match_info().get("name");
    let _ = req.headers().get("accept");
    let _ = req.headers().get("authorization");
    let _ = req.uri().path();
    let _ = req.query_string();
    let _ = params.get("limit");
    let _ = params.get("offset");
    let _ = params.get("page");
    let _ = std::env::var("PORT");
    let _ = std::env::var("HOST");
    let _ = cache().get("items");
    let _ = cache().delete("stale");
    let _ = repository().get("id");
    let _ = repository().delete("old");
    let _ = req.app_data::<web::Data<Store>>();
}
