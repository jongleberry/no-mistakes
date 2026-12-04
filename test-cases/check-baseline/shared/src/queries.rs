fn run(statement: &str) {
    sqlx::query(statement);
    sqlx::query("SELECT id FROM orders WHERE (");
    // no-mistakes-unanalyzable: The offline importer supplies this statement.
    sqlx::query(load_import());
}
