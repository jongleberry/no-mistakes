use actix_web::web;

pub fn register(cfg: &mut web::ServiceConfig) {
    cfg.service(web::scope("/stock").service(
        web::scope("/shelves").route("", web::post().to(add_shelf)),
    ));
}

async fn add_shelf() -> &'static str { "added" }
