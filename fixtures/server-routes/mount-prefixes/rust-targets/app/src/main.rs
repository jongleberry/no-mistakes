mod handlers;

use handlers::{index, list};

fn main() {
    rocket::build().mount("/api", routes![index]);
    actix_web::App::new().service(actix_web::web::scope("/api").service(list));
}
