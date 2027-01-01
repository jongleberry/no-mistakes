fn main() {
    rocket::build().mount("/api", rocket::routes![my_lib::index, external::index]);
    actix_web::App::new()
        .service(actix_web::web::scope("/app").service(my_lib::show))
        .service(actix_web::web::scope("/remote").service(external::show));
}
