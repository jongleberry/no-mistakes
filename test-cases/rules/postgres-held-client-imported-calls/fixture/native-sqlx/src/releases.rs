async fn release(pool: &sqlx::PgPool) {
    let client = pool.acquire().await?;
    drop(&client);
    courier::send().await;
    drop(client);
    courier::send().await;
    let next = pool.acquire().await?;
    mem::drop(next);
    courier::send().await;
}
