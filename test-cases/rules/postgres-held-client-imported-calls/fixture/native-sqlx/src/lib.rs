async fn reserve(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let _second = pool.acquire().await?;
    Ok(())
}

async fn dispatch(primary: &sqlx::PgPool, other: &sqlx::PgPool, early: bool) -> Result<(), sqlx::Error> {
    let client = primary.acquire().await?;
    let moved = client;
    let borrowed = &moved;
    std::mem::drop(borrowed);
    reserve(other).await?;
    let alias = reserve;
    alias(primary).await?;
    if early {
        std::mem::drop(moved);
    }
    courier::send().await;
    Ok(())
}

async fn released(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    std::mem::drop(client);
    courier::send().await;
    reserve(pool).await
}

async fn direct(pool: &sqlx::PgPool, unknown: &OtherPool) -> Result<(), sqlx::Error> {
    let mut client = pool.acquire().await?;
    let _ = client.ping().await?;
    client.ping().await?;
    let unrelated = unknown.acquire().await?;
    std::mem::drop(unrelated);
    let second = pool.acquire().await?;
    std::mem::drop(second);
    return Ok(());
}
