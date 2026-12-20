use sqlx::{PgPool, postgres::PgPool as Database};
use sqlx::PgPool as Primary;
use unrelated::PgPool as Other;

async fn imported(pool: &PgPool, other: &Other) {
    let unrelated = other.acquire().await?;
    courier::send().await;
    let client = pool.acquire().await?;
    pool.acquire().await?;
}

async fn renamed(pool: &Primary) {
    let client = pool.acquire().await?;
    courier::send().await;
}

async fn postgres(pool: &Database) {
    let client = pool.acquire().await?;
    pool.acquire().await?;
}

async fn qualified(pool: &sqlx::postgres::PgPool) {
    let client = pool.acquire().await?;
    courier::send().await;
}
