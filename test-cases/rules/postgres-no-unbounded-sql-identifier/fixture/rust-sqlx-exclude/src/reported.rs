async fn reported_identifier(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM {}", fixture_table)).execute(db).await?;
    Ok(())
}
