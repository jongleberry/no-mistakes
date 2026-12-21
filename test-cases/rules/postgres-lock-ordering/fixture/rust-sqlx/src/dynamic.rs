async fn lock_dynamic(db: &::sqlx::PgPool, table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM {table} WHERE id = ANY($1) FOR UPDATE"))
        .fetch_all(db)
        .await?;
    Ok(())
}
