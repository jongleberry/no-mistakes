fn open() -> &'static sqlx::PgPool {
    static POOL: std::sync::OnceLock<sqlx::PgPool> = std::sync::OnceLock::new();
    POOL.get().unwrap()
}

async fn shared_factory() -> Result<(), sqlx::Error> {
    let a = open();
    let b = open();
    let client = a.acquire().await?;
    let next = b.acquire().await?;
    Ok(())
}

async fn configure(client: sqlx::pool::PoolConnection<sqlx::Postgres>)
    -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>, sqlx::Error> {
    Ok(client)
}

async fn reconfigure(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut client = pool.acquire().await?;
    client = configure(client).await?;
    courier::send().await;
    drop(client);
    Ok(())
}

async fn method(pool: &sqlx::PgPool, service: Service) {
    let mut client = pool.acquire().await?;
    client = (service.configure((client)).await?);
    courier::send().await;
    drop(client);
    courier::send().await;
}

async fn released(pool: &sqlx::PgPool) {
    let mut client = pool.acquire().await?;
    client = (configure((client))).await?;
    drop((client));
    courier::send().await;
}
