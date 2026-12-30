#[get("/bins")]
fn bins() {}

fn app(prefix: &str) {
    rocket::build().mount(prefix, routes![bins]);
}
