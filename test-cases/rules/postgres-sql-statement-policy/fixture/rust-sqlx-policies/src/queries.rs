async fn load(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("TRUNCATE accounts").execute(db).await?;
    ::sqlx::query("SELECT email FROM accounts").fetch_all(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id = $1").fetch_all(db).await?;
    ::sqlx::query(dynamic).fetch_all(db).await?;
    crate::catalog::query("TRUNCATE accounts");
    crate::catalog::query("SELECT email FROM accounts");
    Ok(())
}
