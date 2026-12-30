mod handlers;
mod inner;

fn app() {
    rocket::build().mount("/v1", routes![handlers::bins, handlers::missing]);
}
