pub async fn documented(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    // lock-reason: prevents: lost updates; writer: competing worker
    sqlx::query("UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn undocumented(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE items SET value = 2 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn incomplete(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    // lock-reason: prevents: lost updates
    sqlx::query("UPDATE items SET value = 3 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)")
        .execute(pool)
        .await?;
    Ok(())
}
