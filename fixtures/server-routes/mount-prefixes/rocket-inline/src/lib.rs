mod users {
    #[get("/")]
    pub fn list() {}

    #[get("/detail")]
    pub fn detail() {}
}

fn app() {
    rocket::build()
        .mount("/users", routes![users::list, self::users::detail]);
}
