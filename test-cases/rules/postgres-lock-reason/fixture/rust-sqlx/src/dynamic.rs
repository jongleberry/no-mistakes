async fn reserve_dynamic(db: &::sqlx::PgPool, table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM {table} WHERE id = $1 FOR UPDATE"))
        .fetch_all(db)
        .await?;
    Ok(())
}
