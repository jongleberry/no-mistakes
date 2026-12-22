// join: a reason on only the first, only the last, above, trailing and none.

async fn join_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) /* lock-reason: prevents: double debit; writer: checkout retry worker */, ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db));
    Ok(())
}

async fn join_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db));
    Ok(())
}

async fn join_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    ::tokio::join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db));
    Ok(())
}

async fn join_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db)); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn join_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::join!(::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db), ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db));
    Ok(())
}
