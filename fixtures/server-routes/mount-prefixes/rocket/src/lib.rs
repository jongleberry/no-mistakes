mod handlers;
mod other;

use handlers::bins as imported_bins;

#[get("/bins")]
pub fn bins() {}

fn app(dyn_prefix: &str) {
    rocket::build()
        .mount("/v1", routes![handlers::bins])
        .mount("/v1", routes![handlers::dual])
        .mount("/v2", routes![handlers::dual])
        .mount("/v3", routes![imported_bins])
        .mount("/dyn", dynamic_routes())
        .mount("/v1", routes![handlers::mixed])
        .mount(dyn_prefix, routes![handlers::computed, handlers::mixed]);
}
