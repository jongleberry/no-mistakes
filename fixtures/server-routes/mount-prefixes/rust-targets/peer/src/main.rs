#[get("/main")]
fn index() {}

fn main() {
    rocket::build().mount("/main", routes![index]);
}
