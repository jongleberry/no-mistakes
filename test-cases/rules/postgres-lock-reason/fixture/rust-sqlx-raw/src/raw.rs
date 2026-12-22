async fn raw_function_bare(db: &Db) -> Result<(), Error> {
    r#lock_account_row(db).await?;
    Ok(())
}

async fn raw_function_reasoned(db: &Db) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    r#lock_account_row(db).await?;
    Ok(())
}

async fn raw_method_bare(db: &Db) -> Result<(), Error> {
    db.r#lock_account_row().await?;
    Ok(())
}

async fn raw_method_reasoned(db: &Db) -> Result<(), Error> {
    // lock-reason: prevents: double posting; writer: ledger compactor
    db.r#lock_account_row().await?;
    Ok(())
}

async fn raw_path_bare(db: &Db) -> Result<(), Error> {
    ledger::r#lock_account_row(db).await?;
    Ok(())
}

async fn plain_bare(db: &Db) -> Result<(), Error> {
    lock_account_row(db).await?;
    Ok(())
}
