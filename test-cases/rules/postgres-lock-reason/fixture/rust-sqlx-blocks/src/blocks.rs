async fn match_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    match ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_optional(db).await? {
        Some(_) => {
            // lock-reason: prevents: overlapping posting; writer: ledger compactor
            lock_ledger_row(db).await?;
        }
        None => {}
    }
    Ok(())
}

async fn if_let_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    if let Some(row) = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_optional(db).await? {
        // lock-reason: prevents: overlapping posting; writer: ledger compactor
        lock_ledger_row(db).await?;
    }
    Ok(())
}

async fn for_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    for row in ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_all(db).await? {
        // lock-reason: prevents: overlapping posting; writer: ledger compactor
        lock_ledger_row(db).await?;
    }
    Ok(())
}

async fn while_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    while let Some(row) = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_optional(db).await? {
        // lock-reason: prevents: overlapping posting; writer: ledger compactor
        lock_ledger_row(db).await?;
    }
    Ok(())
}

async fn let_else_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    let Some(row) = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_optional(db).await? else {
        // lock-reason: prevents: overlapping posting; writer: ledger compactor
        lock_ledger_row(db).await?;
        return Ok(());
    };
    Ok(())
}

async fn helper_header(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    if let Some(row) = lock_ledger_row(db).await? {
        // lock-reason: prevents: double debit; writer: checkout retry worker
        ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_all(db).await?;
    }
    Ok(())
}

async fn method_helper_header(&self, id: i64) -> Result<(), ::sqlx::Error> {
    match self
        .repo
        .lock_ledger_row(id)
        .await?
    {
        Some(_) => {
            // lock-reason: prevents: overlapping posting; writer: ledger compactor
            self.repo.lock_ledger_row(id).await?;
        }
        None => {}
    }
    Ok(())
}

async fn header_with_reason(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    for row in ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_all(db).await? {
        println!("{:?}", row.len());
    }
    Ok(())
}
