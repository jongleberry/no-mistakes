#[get("/other")]
fn index() {}

fn register() {
    rocket::build().mount("/crate", routes![crate::index]);
}
