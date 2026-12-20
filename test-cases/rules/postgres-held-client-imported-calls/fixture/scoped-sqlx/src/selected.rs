async fn checkout(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let first = pool.acquire().await?;
    let second = pool.acquire().await?;
    Ok(())
}
