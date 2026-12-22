async fn let_executor_reasoned(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    let rows =
        ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
            .fetch_all(db)
            .await?;
    Ok(())
}

async fn let_executor_bare(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    let rows =
        ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE")
            .fetch_all(db)
            .await?;
    Ok(())
}

async fn let_function_reasoned(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    // lock-reason: prevents: overlapping posting; writer: ledger compactor
    let locked =
        lock_ledger_row(db)
            .await?;
    Ok(())
}

async fn let_function_bare(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    let locked =
        lock_ledger_row(db)
            .await?;
    Ok(())
}

async fn chain_method_reasoned(&self, id: i64) -> Result<(), ::sqlx::Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    self.repo
        .lock_ledger_row(id)
        .await?;
    Ok(())
}

async fn chain_method_bare(&self, id: i64) -> Result<(), ::sqlx::Error> {
    self.repo
        .lock_ledger_row(id)
        .await?;
    Ok(())
}

async fn trailing_executor_reasoned(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?; // lock-reason: prevents: double debit; writer: checkout retry worker
    Ok(())
}

async fn trailing_executor_bare(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn trailing_method_reasoned(&self, id: i64) -> Result<(), ::sqlx::Error> {
    self.repo
        .lock_ledger_row(id)
        .await?; // lock-reason: prevents: overlapping posting; writer: ledger compactor
    Ok(())
}

async fn trailing_method_bare(&self, id: i64) -> Result<(), ::sqlx::Error> {
    self.repo
        .lock_ledger_row(id)
        .await?;
    Ok(())
}
