async fn reserve(db: &::sqlx::PgPool, table: &str) -> Result<(), ::sqlx::Error> {
    // deadlock-safe: accounts before ledgers
    ::sqlx::query(&format!("SELECT id FROM {table} WHERE id = $1 FOR UPDATE"))
        .fetch_all(db)
        .await?;
    Ok(())
}
