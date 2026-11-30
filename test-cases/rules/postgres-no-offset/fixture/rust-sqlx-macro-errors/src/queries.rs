fn check_incomplete_calls() {
    ::sqlx::query_as!();
    ::sqlx::query_as!(Account);
    ::sqlx::query!();
    ::sqlx::query!("SELECT id FROM accounts OFFSET 1" missing_comma);
    ::sqlx::query!("SELECT id FROM accounts OFFSET 2", ,);
    ::sqlx::query_as!(Account, "SELECT id FROM accounts OFFSET 3");
}
