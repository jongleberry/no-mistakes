struct Handler;
impl Handler {
    fn fetch(&self, c: reqwest::Client, url: &str) {
        c.get(url);
    }
}
#[actix_web::get("/items")]
async fn items() {}
