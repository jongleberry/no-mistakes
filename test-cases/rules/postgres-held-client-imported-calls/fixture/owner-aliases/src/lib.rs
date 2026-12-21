use shared::Gate;

async fn generic(pool: &sqlx::PgPool) {
    let db: &sqlx::Pool<sqlx::Postgres> = pool;
    let client = db.acquire().await?;
    courier::send().await;
}

async fn inferred(pool: &sqlx::PgPool) {
    let db: &_ = pool;
    let client = db.acquire().await?;
    courier::send().await;
}

async fn reassign<'a>(mut db: &'a sqlx::Pool<sqlx::Postgres>, pool: &'a sqlx::PgPool) {
    db = pool;
    let client = db.acquire().await?;
    courier::send().await;
    pool.acquire().await?;
}

async fn receiver(pool: &sqlx::PgPool) {
    let mut client = pool.acquire().await?;
    client = client.configure().await?;
    courier::send().await;
}

async fn released(pool: &sqlx::PgPool) {
    let mut client = pool.acquire().await?;
    client = (client).configure().await?;
    drop(client);
    courier::send().await;
}

async fn permits(source: &Gate) {
    let known: &tokio::sync::Semaphore = source;
    known.acquire().await;
    courier::send().await;
}
