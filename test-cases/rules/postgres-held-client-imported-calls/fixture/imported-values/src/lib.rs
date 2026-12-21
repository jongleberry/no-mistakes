use crate::db::POOL;
use crate::db::SECONDARY as fallback;

async fn direct() {
    POOL.acquire().await?;
}

async fn cloned() {
    let pool = POOL.clone();
    pool.acquire().await?;
}

async fn renamed() {
    fallback.acquire().await?;
}

async fn parameter(fallback: &tokio::sync::Semaphore) {
    fallback.acquire().await?;
}

async fn local(permits: &tokio::sync::Semaphore) {
    let fallback = permits;
    fallback.acquire().await?;
}
