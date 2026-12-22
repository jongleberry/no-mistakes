async fn lock_unordered(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn lock_ordered(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn lock_declared_safe(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    /* deadlock-safe: callers pass ids already sorted */
    ::sqlx::query("SELECT id FROM accounts WHERE id = ANY($1) FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn lock_one_row(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .fetch_all(db)
        .await?;
    Ok(())
}
