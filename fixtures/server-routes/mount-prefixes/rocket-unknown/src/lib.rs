mod known;
mod other;
mod users;

fn app() {
    let mut routes = routes![users::index];
    rocket::build()
        .mount("/api", routes)
        .mount("/fixed", routes![known::index]);
}
