#[get("/speed")]
fn index() {}

fn main() {
    rocket::build().mount("/speed", routes![index]);
}
