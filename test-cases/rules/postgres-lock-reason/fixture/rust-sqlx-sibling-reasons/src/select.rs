// select: a reason on only the first, only the last, above, trailing and none.

async fn select_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::select! { _ = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) /* lock-reason: prevents: double debit; writer: checkout retry worker */ => 1, _ = ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db) => 2 };
    Ok(())
}

async fn select_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::select! { _ = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) => 1, /* lock-reason: prevents: double posting; writer: ledger compactor */ _ = ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db) => 2 };
    Ok(())
}

async fn select_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    ::tokio::select! { _ = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) => 1, _ = ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db) => 2 };
    Ok(())
}

async fn select_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::select! { _ = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) => 1, _ = ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db) => 2 }; // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn select_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    ::tokio::select! { _ = ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE").fetch_one(db) => 1, _ = ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR SHARE").fetch_one(db) => 2 };
    Ok(())
}
