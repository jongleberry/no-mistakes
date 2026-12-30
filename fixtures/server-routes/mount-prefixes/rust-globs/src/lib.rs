mod handlers;
mod exports;
mod config;

#[get("/root")]
fn index() {}

mod first {
    #[get("/first")]
    pub fn list() {}
}

mod second {
    #[get("/second")]
    pub fn list() {}
}

fn a() {
    use first::*;
    rocket::build().mount("/a", routes![list]);
}

fn b() {
    use second::list as item;
    rocket::build().mount("/b", routes![item]);
}

fn c() {
    use first::list as item;
    use second::*;
    rocket::build().mount("/c", routes![item]);
}

fn explicit() {
    use first::*;
    use second::list;
    rocket::build().mount("/explicit", routes![list]);
}

fn ambiguous() {
    use first::*;
    use second::*;
    rocket::build().mount("/ambiguous", routes![list]);
}

fn cross() {
    use exports::*;
    rocket::build()
        .mount("/export", routes![shared])
        .mount("/inline", routes![handlers::v1::nested]);
}

fn actix() {
    use exports::*;
    web::scope("/api").service(web::scope("/v1").service(shared));
}

fn ambiguous_service() {
    use first::*;
    use second::*;
    web::scope("/unknown").service(list);
}
