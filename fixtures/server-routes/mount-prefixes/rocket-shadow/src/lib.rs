mod users {
    #[get("/")]
    pub fn list() {}
}

mod v1 {
    pub mod users {
        #[get("/")]
        pub fn list() {}
    }

    fn app() {
        rocket::build().mount("/v1/users", routes![users::list]);
    }
}

mod v2 {
    pub mod users {
        #[get("/")]
        pub fn list() {}
    }

    fn app() {
        rocket::build().mount("/v2/users", routes![users::list]);
    }
}
