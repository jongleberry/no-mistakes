// try_join: a reason on only the first, only the last, above, trailing and none.

async fn try_join_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::try_join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) /* lock-reason: prevents: double debit; writer: checkout retry worker */, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db))?;
    Ok(())
}

async fn try_join_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::try_join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db))?;
    Ok(())
}

async fn try_join_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    ::tokio::try_join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db))?;
    Ok(())
}

async fn try_join_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::try_join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db))?; // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn try_join_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::try_join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db))?;
    Ok(())
}
