fn load() {
    sqlx::query("SELECT id FROM orders OFFSET 1 -- no-mistakes-disable-line postgres-no-offset");
    // no-mistakes-disable-next-line postgres-no-offset
    sqlx::query("SELECT id FROM orders OFFSET 1");
}
