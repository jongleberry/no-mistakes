fn calls() {
    ::sqlx::query(("SELECT email
        FROM accounts OFFSET 4"));
    ::sqlx::query_scalar("SELECT id FROM accounts OFFSET 9");
    (|| {})();
    helper("SELECT id FROM accounts OFFSET 10");
}
