async fn reserve(pool: &sqlx::PgPool) {
    let second = pool.acquire().await?;
}

async fn helper(pool: &sqlx::PgPool) {
    let client = pool.acquire().await?;
    return reserve(pool).await;
    courier::send().await;
}

async fn external(pool: &sqlx::PgPool) {
    let client = pool.acquire().await?;
    return courier::send().await;
}

async fn early(pool: &sqlx::PgPool) {
    let client = pool.acquire().await?;
    return;
    courier::send().await;
}
