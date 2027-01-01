#[get("/bins")]
fn bins() {}

fn app(prefix: &str) {
    rocket::build().mount("/v1", routes![bins]);
}
