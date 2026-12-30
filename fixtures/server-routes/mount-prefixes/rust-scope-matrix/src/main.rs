use axum::{routing::get, Router};

#[rocket::get("/bare")]
fn bare_handler() {}

mod m1 {
    #[rocket::get("/mod-path")]
    pub fn mod_handler() {}

    #[rocket::get("/from-super")]
    pub fn mount_super() {
        rocket::build().mount("/sup", rocket::routes![super::bare_handler]);
    }
}

mod imported {
    #[rocket::get("/via-use")]
    pub fn used_handler() {}
}

mod aliased {
    #[rocket::get("/via-alias")]
    pub fn orig_handler() {}
}

mod outer {
    pub mod inner {
        #[rocket::get("/deep")]
        pub fn deep_handler() {}
    }

    pub fn mount_from_outer() {
        rocket::build()
            .mount("/outer-rel", rocket::routes![inner::deep_handler])
            .mount("/outer-self", rocket::routes![self::inner::deep_handler]);
    }
}

mod alpha {
    #[rocket::get("/same")]
    pub fn same() {}
}

mod beta {
    #[rocket::get("/same")]
    pub fn same() {}
}

mod actix_mod {
    use actix_web::{get, web, App};

    #[get("/items")]
    pub async fn list() {}

    pub fn configure() {
        App::new().service(web::scope("/actix-local").service(list));
    }
}

mod actix_imported {
    use actix_web::get;

    #[get("/ext")]
    pub async fn ext_list() {}
}

mod axum_routes {
    use axum::{routing::get, Router};

    async fn leaf() {}
    async fn inner_leaf() {}

    pub fn sub() -> Router {
        Router::new().route("/sub", get(inner_leaf))
    }

    pub fn router() -> Router {
        Router::new()
            .route("/top", get(leaf))
            .nest("/nested", sub())
    }
}

fn rocket_app() {
    use aliased::orig_handler as aliased_h;
    use imported::used_handler;

    rocket::build()
        .mount("/bare", rocket::routes![bare_handler])
        .mount("/mod", rocket::routes![m1::mod_handler])
        .mount("/crate-bare", rocket::routes![crate::bare_handler])
        .mount("/crate-mod", rocket::routes![crate::m1::mod_handler])
        .mount("/self-bare", rocket::routes![self::bare_handler])
        .mount("/self-mod", rocket::routes![self::m1::mod_handler])
        .mount("/use", rocket::routes![used_handler])
        .mount("/alias", rocket::routes![aliased_h])
        .mount("/deep-root", rocket::routes![outer::inner::deep_handler])
        .mount("/alpha", rocket::routes![alpha::same])
        .mount("/beta", rocket::routes![beta::same]);
}

fn actix_app() {
    use actix_imported::ext_list;

    actix_web::App::new()
        .service(actix_web::web::scope("/actix-use").service(ext_list))
        .service(actix_web::web::scope("/actix-qual").service(actix_mod::list));
}

fn axum_app() -> Router {
    use axum_routes::router as used_router;

    let discarded = || {
        axum_routes::router();
        Router::new()
    };
    let _ = discarded;
    Router::new()
        .nest("/api", axum_routes::router())
        .nest("/api-use", used_router())
}

#[actix_web::get("/root")]
async fn root_handler() {}

mod config {
    use super::*;

    pub fn configure() {
        actix_web::web::scope("/parent").service(root_handler);
    }
}

mod helpers {
    pub fn users() -> Router {
        Router::new().route("/users", get(list))
    }
}

fn from_glob() -> Router {
    use helpers::*;
    Router::new().nest("/glob", users())
}

mod handlers {
    #[rocket::get("/list")]
    pub fn list() {}
}

mod grouped {
    use crate::handlers::{self};

    pub fn mount() {
        rocket::build().mount("/grouped", routes![handlers::list]);
    }
}
