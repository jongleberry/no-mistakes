use crate::storage::Database;
use sqlx::PgPool as Primary;
type Ledger = Primary;

async fn typed(pool: &Ledger) {
    let client: PoolConnection<Postgres> = pool.acquire().await?;
    pool.acquire().await?;
    drop(client);
    courier::send().await;
}

async fn opaque(pool: &Database) {
    let client = pool.acquire().await?;
    courier::send().await;
}

fn connect() -> sqlx::PgPool { todo!() }

async fn factory() {
    let pool = connect();
    let client = pool.acquire().await?;
    courier::send().await;
}

async fn remote() {
    let pool = storage::open().await?;
    let client = pool.acquire().await?;
    courier::send().await;
}

type Gate = Semaphore;
async fn unrelated(pool: &Gate) {
    let permit: Permit = pool.acquire().await?;
    courier::send().await;
}

mod shim {
    pub use sqlx::PgPool as Store;
}
use shim::{Store as Catalog};
type Registry = Catalog;

async fn via_module(pool: &Registry) {
    let client = pool.acquire().await?;
    courier::send().await;
}

fn gate() -> Gate { todo!() }

async fn known_other() {
    let limiter = gate();
    let permit = limiter.acquire().await?;
    courier::send().await;
}

async fn released(pool: &sqlx::PgPool) {
    let client: PoolConnection<Postgres> = pool.acquire().await?;
    drop(client);
    courier::send().await;
}

async fn shared(pool: &Primary) {
    let alias: Primary = pool.clone();
    let client = alias.acquire().await?;
    let second = pool.clone();
    second.acquire().await?;
}

async fn unresolved_alias(pool: &Database) {
    let copy = pool.clone();
    let client = copy.acquire().await?;
}

async fn annotated() {
    let pool: Database = open();
    let client = pool.acquire().await?;
}
