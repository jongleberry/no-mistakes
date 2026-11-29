use sqlx;

impl Example {
    fn queries(&self) {
        sqlx::query!("SELECT id FROM accounts OFFSET 18");
    }
}
