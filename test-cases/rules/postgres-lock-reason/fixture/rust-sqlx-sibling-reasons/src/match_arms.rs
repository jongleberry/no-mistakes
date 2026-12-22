// match_arms: a reason on only the first, only the last, above, trailing and none.

async fn match_arms_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = match mode { Mode::Debit => lock_debit_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, Mode::Credit => ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, _ => 0 };
    Ok(())
}

async fn match_arms_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = match mode { Mode::Debit => lock_debit_row(db).await?, /* lock-reason: prevents: double posting; writer: ledger compactor */ Mode::Credit => ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, _ => 0 };
    Ok(())
}

async fn match_arms_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    let _x = match mode { Mode::Debit => lock_debit_row(db).await?, Mode::Credit => ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, _ => 0 };
    Ok(())
}

async fn match_arms_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = match mode { Mode::Debit => lock_debit_row(db).await?, Mode::Credit => ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, _ => 0 }; // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn match_arms_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = match mode { Mode::Debit => lock_debit_row(db).await?, Mode::Credit => ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, _ => 0 };
    Ok(())
}
