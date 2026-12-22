// Each `*_reported` function documents only its later sibling, so the earlier
// sibling's lock is reported. Each `*_clean` twin documents every sibling.
async fn match_arms_reported(mode: Mode, db: &Db) -> Result<(), Error> {
    match mode {
        Mode::Debit => lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        Mode::Credit => lock_ledger_row(db).await?,
    }
    Ok(())
}

async fn match_arms_clean(mode: Mode, db: &Db) -> Result<(), Error> {
    match mode {
        // lock-reason: prevents: double debit; writer: checkout retry worker
        Mode::Debit => lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        Mode::Credit => lock_ledger_row(db).await?,
    }
    Ok(())
}

async fn match_arms_one_line_reported(mode: Mode, db: &Db) -> Result<(), Error> {
    match mode {
        Mode::Debit => lock_ledger_row(db).await?, /* lock-reason: prevents: double posting; writer: ledger compactor */ Mode::Credit => lock_ledger_row(db).await?,
    }
    Ok(())
}

async fn match_arms_one_line_clean(mode: Mode, db: &Db) -> Result<(), Error> {
    match mode {
        Mode::Debit => lock_ledger_row(db).await?, // lock-reason: prevents: double posting; writer: ledger compactor
        Mode::Credit => lock_ledger_row(db).await?, /* lock-reason: prevents: overdraft; writer: payout worker */
        _ => {}
    }
    Ok(())
}

async fn if_else_reported(paid: bool, db: &Db) -> Result<(), Error> {
    let _ = if paid { lock_ledger_row(db).await? } else { /* lock-reason: prevents: double posting; writer: ledger compactor */ lock_ledger_row(db).await? };
    Ok(())
}

async fn if_else_clean(paid: bool, db: &Db) -> Result<(), Error> {
    let _ = if paid { /* lock-reason: prevents: double debit; writer: checkout retry worker */ lock_ledger_row(db).await? } else { /* lock-reason: prevents: double posting; writer: ledger compactor */ lock_ledger_row(db).await? };
    Ok(())
}

async fn closures_reported(db: &Db) -> Result<(), Error> {
    run_both(
        || lock_ledger_row(db),
        // lock-reason: prevents: double posting; writer: ledger compactor
        || lock_ledger_row(db),
    )
    .await
}

async fn closures_clean(db: &Db) -> Result<(), Error> {
    run_both(
        // lock-reason: prevents: double debit; writer: checkout retry worker
        || lock_ledger_row(db),
        // lock-reason: prevents: double posting; writer: ledger compactor
        || lock_ledger_row(db),
    )
    .await
}

async fn macro_arguments(db: &Db) -> Result<(), Error> {
    // Calls inside macro bodies are not seen, so this holds no lock sites.
    tokio::try_join!(lock_ledger_row(db), lock_ledger_row(db))?;
    Ok(())
}

async fn tuple_elements_reported(db: &Db) -> Result<(), Error> {
    let _pair = (
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn tuple_elements_clean(db: &Db) -> Result<(), Error> {
    let _pair = (
        // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn array_elements_reported(db: &Db) -> Result<(), Error> {
    let _rows = [
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    ];
    Ok(())
}

async fn array_elements_clean(db: &Db) -> Result<(), Error> {
    let _rows = [
        // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    ];
    Ok(())
}

async fn method_arguments_reported(db: &Db, report: &Report) -> Result<(), Error> {
    report.merge(
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn method_arguments_clean(db: &Db, report: &Report) -> Result<(), Error> {
    report.merge(
        // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn function_arguments_reported(db: &Db) -> Result<(), Error> {
    merge(
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn function_arguments_clean(db: &Db) -> Result<(), Error> {
    merge(
        // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn struct_fields_reported(db: &Db) -> Result<(), Error> {
    let _entry = Entry {
        debit: lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        credit: lock_ledger_row(db).await?,
    };
    Ok(())
}

async fn struct_fields_clean(db: &Db) -> Result<(), Error> {
    let _entry = Entry {
        // lock-reason: prevents: double debit; writer: checkout retry worker
        debit: lock_ledger_row(db).await?,
        // lock-reason: prevents: double posting; writer: ledger compactor
        credit: lock_ledger_row(db).await?,
    };
    Ok(())
}

async fn statement_reason_covers_every_sibling(db: &Db) -> Result<(), Error> {
    // lock-reason: prevents: double posting; writer: ledger compactor
    let _pair = (
        lock_ledger_row(db).await?,
        lock_ledger_row(db).await?,
    );
    Ok(())
}

async fn trailing_statement_reason_covers_last_sibling(db: &Db) -> Result<(), Error> {
    let _pair = (
        // lock-reason: prevents: double debit; writer: checkout retry worker
        lock_ledger_row(db).await?,
        lock_ledger_row(db).await?,
    ); // lock-reason: prevents: double posting; writer: ledger compactor
    Ok(())
}
