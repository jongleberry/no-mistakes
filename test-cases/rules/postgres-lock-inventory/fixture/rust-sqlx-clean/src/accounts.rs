async fn read_accounts(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1")
        .fetch_all(db)
        .await?;
    Ok(())
}
