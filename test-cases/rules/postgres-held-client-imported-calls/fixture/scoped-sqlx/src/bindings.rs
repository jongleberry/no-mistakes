async fn factory(db: &Database) -> Result<(), sqlx::Error> {
    let pool = db.open();
    let _client = pool.acquire().await?;
    Ok(())
}

async fn replace(a: &sqlx::PgPool, b: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut client = a.acquire().await?;
    client = b.acquire().await?;
    drop(client);
    let _next = a.acquire().await?;
    Ok(())
}

async fn shadow(a: &sqlx::PgPool, b: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = a.acquire().await?;
    let client = b.acquire().await?;
    drop(client);
    let alias = a.clone();
    let _next = alias.acquire().await?;
    Ok(())
}
