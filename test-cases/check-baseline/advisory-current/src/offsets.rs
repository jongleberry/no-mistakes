fn run() {
    sqlx::query("SELECT id FROM orders OFFSET 3");
}
