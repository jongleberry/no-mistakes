fn concatenated(sql: &str) {
    ::sqlx::query!(
        ("SELECT id FROM accounts " +
         "OFFSET 3")
    );
    ::sqlx::query!("SELECT id FROM accounts " + sql);
}
