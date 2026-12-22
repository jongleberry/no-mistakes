// Reason positions around a sibling's separator. `_clean` functions are accepted; `_reported` functions flag the lock named in their comment.

async fn match_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    match mode {
        Mode::Debit => lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, Mode::Credit => lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */,
        _ => {}
    }
    Ok(())
}

async fn tuple_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _t = (lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */, other());
    Ok(())
}

async fn array_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _a = [lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */, other()];
    Ok(())
}

async fn call_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */, other());
    Ok(())
}

async fn method_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    report.merge(lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */, other());
    Ok(())
}

async fn closure_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    run_both(|| lock_ledger_row(db) /* lock-reason: prevents: double debit; writer: checkout retry worker */, || lock_ledger_row(db) /* lock-reason: prevents: double posting; writer: ledger compactor */, other);
    Ok(())
}

async fn struct_before_comma_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _e = Entry { debit: lock_ledger_row(db).await? /* lock-reason: prevents: double debit; writer: checkout retry worker */, credit: lock_ledger_row(db).await? /* lock-reason: prevents: double posting; writer: ledger compactor */, note: other() };
    Ok(())
}

async fn else_before_keyword_one_line_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    let _x = if paid { lock_ledger_row(db).await? } /* lock-reason: prevents: double debit; writer: checkout retry worker */ else { /* lock-reason: prevents: double posting; writer: ledger compactor */ lock_ledger_row(db).await? };
    Ok(())
}

async fn call_before_comma_separate_lines_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(
        lock_ledger_row(db).await? // lock-reason: prevents: double debit; writer: checkout retry worker
        ,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
        other(),
    );
    Ok(())
}

async fn call_after_comma_one_line_reported(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(lock_ledger_row(db).await?, /* lock-reason: prevents: double posting; writer: ledger compactor */ lock_ledger_row(db).await?);
    Ok(())
}

async fn call_after_comma_separate_lines_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(
        lock_ledger_row(db).await?, // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?, // lock-reason: prevents: double posting; writer: ledger compactor
        other(),
    );
    Ok(())
}

async fn trailing_statement_single_lock_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    with_timeout(lock_ledger_row(db), LIMIT); // lock-reason: prevents: double debit; writer: checkout retry worker
    Ok(())
}

async fn trailing_statement_single_lock_separate_lines_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    with_timeout(
        lock_ledger_row(db),
        LIMIT,
    ); // lock-reason: prevents: double debit; writer: checkout retry worker
    Ok(())
}

async fn trailing_statement_method_single_lock_clean(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    report.merge(lock_ledger_row(db).await?, LIMIT); // lock-reason: prevents: double debit; writer: checkout retry worker
    Ok(())
}

async fn trailing_statement_two_locks_reported(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(lock_ledger_row(db).await?, lock_ledger_row(db).await?); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}

async fn trailing_statement_two_locks_separate_lines_reported(db: &Db, mode: Mode, paid: bool) -> Result<(), Error> {
    consume(
        lock_ledger_row(db).await?,
        lock_ledger_row(db).await?,
    ); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}
