async fn ship(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    courier::send().await;
    std::mem::drop(client);
    Ok(())
}
