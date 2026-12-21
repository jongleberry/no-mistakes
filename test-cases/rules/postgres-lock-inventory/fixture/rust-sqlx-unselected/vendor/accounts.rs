async fn reserve(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    // deadlock-safe: accounts before ledgers
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    lock_account_row(db).await?;
    ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}
