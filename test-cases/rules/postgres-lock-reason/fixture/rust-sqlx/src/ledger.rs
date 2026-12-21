async fn reserve_with_reasons(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    // lock-reason: prevents: overlapping posting; writer: ledger compactor
    lock_ledger_row(db).await?;
    Ok(())
}

async fn reserve_without_reasons(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    lock_ledger_row(db).await?;
    Ok(())
}

async fn read_only(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1")
        .fetch_all(db)
        .await?;
    Ok(())
}
