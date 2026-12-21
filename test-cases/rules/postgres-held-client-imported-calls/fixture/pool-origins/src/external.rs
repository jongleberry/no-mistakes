use shared::Database;
use shared::prelude::*;

async fn checkout(pool: &Database) {
    let client = pool.acquire().await?;
    courier::send().await;
}
