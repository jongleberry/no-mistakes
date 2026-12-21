async fn checkout(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let first = pool.acquire().await?;
    let second = pool.acquire().await?;
    Ok(())
}

async fn held(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    (pool).clone().acquire().await?;
    Ok(())
}

async fn separate(pool: sqlx::PgPool, other: sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    (other).clone().acquire().await?;
    Ok(())
}

async fn opaque(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    storage::refresh((pool).clone()).await?;
    Ok(())
}
