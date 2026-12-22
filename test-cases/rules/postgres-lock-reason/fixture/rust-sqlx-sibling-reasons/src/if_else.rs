// if_else: a reason on only the first, only the last, above, trailing and none.

async fn if_else_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = if paid { lock_debit_row(db).await? } /* lock-reason: prevents: double debit; writer: checkout retry worker */ else { ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await? };
    Ok(())
}

async fn if_else_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = if paid { lock_debit_row(db).await? } else { /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await? };
    Ok(())
}

async fn if_else_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    let _x = if paid { lock_debit_row(db).await? } else { ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await? };
    Ok(())
}

async fn if_else_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = if paid { lock_debit_row(db).await? } else { ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await? }; // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn if_else_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = if paid { lock_debit_row(db).await? } else { ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await? };
    Ok(())
}
