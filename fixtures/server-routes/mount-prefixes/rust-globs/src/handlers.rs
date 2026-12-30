#[get("/shared")]
pub fn shared() {}

pub mod v1 {
    #[get("/nested")]
    pub fn nested() {}
}
