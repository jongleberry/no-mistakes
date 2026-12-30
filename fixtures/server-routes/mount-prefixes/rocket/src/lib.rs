mod handlers;
mod other;

#[get("/bins")]
pub fn bins() {}

fn app(dyn_prefix: &str) {
    rocket::build()
        .mount("/v1", routes![handlers::bins])
        .mount("/v1", routes![handlers::dual])
        .mount("/v2", routes![handlers::dual])
        .mount(dyn_prefix, routes![handlers::computed]);
}
