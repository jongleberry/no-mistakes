// struct_fields: a reason on only the first, only the last, above, trailing and none.

async fn struct_fields_first(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = Entry { debit: lock_debit_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, credit: ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, note: other() };
    Ok(())
}

async fn struct_fields_last(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = Entry { debit: lock_debit_row(db).await?, credit: /* lock-reason: prevents: double posting; writer: ledger compactor */ ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, note: other() };
    Ok(())
}

async fn struct_fields_above(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    // lock-reason: prevents: double debit; writer: checkout retry worker
    let _x = Entry { debit: lock_debit_row(db).await?, credit: ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, note: other() };
    Ok(())
}

async fn struct_fields_trailing(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = Entry { debit: lock_debit_row(db).await?, credit: ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, note: other() }; // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn struct_fields_none(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = Entry { debit: lock_debit_row(db).await?, credit: ::sqlx::query("SELECT id FROM ledgers WHERE id = $1 FOR UPDATE").fetch_one(db).await?, note: other() };
    Ok(())
}
