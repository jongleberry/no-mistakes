async fn check(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("SELECT pg_sleep(1)").execute(db).await?;
    ::sqlx::query("SELECT DISTINCT id FROM accounts").execute(db).await?;
    ::sqlx::query("SELECT a.id, b.email, c.name FROM accounts a LEFT JOIN accounts b ON b.id = a.id LEFT JOIN accounts c ON c.id = a.id").execute(db).await?;
    ::sqlx::query("ALTER TABLE accounts DROP COLUMN email").execute(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id = $1").execute(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id = $1").execute(db).await?;
    ::sqlx::query(dynamic).execute(db).await?;
    crate::other::query("SELECT pg_sleep(1)");
    crate::other::query("SELECT DISTINCT id FROM accounts");
    crate::other::query("SELECT a.id, b.email, c.name FROM accounts a LEFT JOIN accounts b ON b.id = a.id LEFT JOIN accounts c ON c.id = a.id");
    crate::other::query("ALTER TABLE accounts DROP COLUMN email");
    Ok(())
}
