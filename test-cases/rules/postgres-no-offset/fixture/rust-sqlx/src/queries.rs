async fn load(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(
        r#"SELECT *
        FROM accounts
        OFFSET 2"#
    ).fetch_all(db).await?;
    ::sqlx::query_as::<_, (String,)>(
        "SELECT email FROM accounts LIMIT 10"
    ).fetch_all(db).await?;
    ::sqlx::query(dynamic).fetch_all(db).await?;
    crate::catalog::query("SELECT * FROM accounts OFFSET 2");
    // no-mistakes-disable-next-line postgres-no-offset
    ::sqlx::query("SELECT email FROM accounts LIMIT 10 OFFSET 2").fetch_all(db).await?;
    ::sqlx::query("SELECT email FROM accounts WHERE id::text = $1 LIMIT 10").fetch_all(db).await?;
    Ok(())
}

fn escaped() {
    ::sqlx::query("SELECT id\nFROM accounts
        LIMIT 10 OFFSET 2");
}
