// closure_arguments: a reason on only the first, only the last, above, trailing and none.

async fn closure_arguments_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    run_both(|| lock_debit_row(db) /* lock-reason: prevents: double debit; writer: checkout retry worker */, || ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db), other);
    Ok(())
}

async fn closure_arguments_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    run_both(|| lock_debit_row(db), || /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db), other);
    Ok(())
}

async fn closure_arguments_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    run_both(|| lock_debit_row(db), || ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db), other);
    Ok(())
}

async fn closure_arguments_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    run_both(|| lock_debit_row(db), || ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db), other); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn closure_arguments_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    run_both(|| lock_debit_row(db), || ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db), other);
    Ok(())
}
