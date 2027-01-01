#[get("/admin")]
fn index() {}

fn main() {
    rocket::build().mount("/admin", routes![index]);
}

fn shared() {
    rocket::build().mount("/lib", routes![app_server::index]);
}
