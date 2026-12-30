mod users {
    #[get("/")]
    pub fn list() {}
}

fn app() {
    rocket::build().mount("/users", routes![users::list]);
}
