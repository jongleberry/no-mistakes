use tokio::sync::Semaphore;
use std::sync::Arc;
use shared::Semaphore as Reexport;

struct Gates {
    permits: Arc<Semaphore>,
    database: Arc<Reexport>,
}

async fn wait(permits: &Semaphore, shared: Arc<Semaphore>, gates: &Gates) {
    let first = permits.acquire().await;
    let second = shared.acquire().await;
    let local = Semaphore::new(1);
    let third = local.acquire().await;
    let wrapped = Arc::new(tokio::sync::Semaphore::new(1));
    let fourth = wrapped.acquire().await;
    let cloned = gates.permits.clone();
    let fifth = cloned.acquire().await;
    courier::send().await;
    let unknown = gates.database.clone();
    unknown.acquire().await;
    let opaque = Arc::new(storage::open());
    opaque.acquire().await;
}

async fn ambiguous(pool: &Reexport) {
    pool.acquire().await;
}

async fn annotated() {
    let permits: tokio::sync::Semaphore = storage::permits();
    permits.acquire().await;
    let shared: Arc<Semaphore> = storage::gates().permits.clone();
    shared.acquire().await;
    courier::send().await;
}
