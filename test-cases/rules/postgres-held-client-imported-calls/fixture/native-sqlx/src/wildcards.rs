async fn reserve(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let _ = pool.acquire().await?;
    Ok(())
}

async fn held_wildcards(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    let _ = pool.acquire().await?;
    let _ = reserve(pool).await?;
    let _ = courier::send().await;
    drop(client);
    Ok(())
}

async fn unheld_wildcard_drops_immediately(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let _ = pool.acquire().await?;
    courier::send().await;
    let client = pool.acquire().await?;
    let _ = std::mem::drop(client);
    courier::send().await;
    Ok(())
}
