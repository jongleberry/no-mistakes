#[get("/index")]
fn index() {}

fn app() {
    let extra = routes![index];
    rocket::build().mount("/v1", routes![index]).mount("/other", extra);
}
