async fn check(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("ALTER TABLE accounts DROP COLUMN email").execute(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id = $1").execute(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id = $1").execute(db).await?;
    ::sqlx::query(dynamic).execute(db).await?;
    crate::other::query("ALTER TABLE accounts DROP COLUMN email");
    Ok(())
}
