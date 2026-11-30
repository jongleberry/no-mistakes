fn calls() {
    ::sqlx::query(("SELECT email
        FROM accounts OFFSET 4"));
    ::sqlx::query_scalar("SELECT id FROM accounts OFFSET 9");
    (|| {})();
    helper("SELECT id FROM accounts OFFSET 10");
    ((::sqlx::query))("SELECT id FROM accounts OFFSET 5");
    ((sqlx::query))("SELECT id FROM accounts OFFSET 11");
}

mod sqlx {
    pub fn query(_: &str) {}
}
