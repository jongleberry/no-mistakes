#[get("/demo")]
fn index() {}

fn main() {
    rocket::build().mount("/demo", routes![index]);
}
