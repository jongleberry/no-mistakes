// tuple: a reason on only the first, only the last, above, trailing and none.

async fn tuple_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = (lock_debit_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, other());
    Ok(())
}

async fn tuple_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = (lock_debit_row(db).await?, /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, other());
    Ok(())
}

async fn tuple_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    let _x = (lock_debit_row(db).await?, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, other());
    Ok(())
}

async fn tuple_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = (lock_debit_row(db).await?, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, other()); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn tuple_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = (lock_debit_row(db).await?, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, other());
    Ok(())
}
