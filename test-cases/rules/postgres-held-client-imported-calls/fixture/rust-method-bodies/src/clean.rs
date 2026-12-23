use sqlx::PgPool;
use tokio::sync::Semaphore;

struct Worker {
    permits: Semaphore,
}

impl Worker {
    async fn method(&self, pool: PgPool) -> Result<(), sqlx::Error> {
        let client = pool.acquire().await?;
        drop(client);
        pool.acquire().await?;
        Ok(())
    }

    async fn permit_field(&self) {
        self.permits.acquire().await;
    }

    async fn helper(&self, pool: PgPool) -> Result<(), sqlx::Error> {
        pool.acquire().await?;
        Ok(())
    }
}

// A method is not callable by its bare name, so this is not the method above.
async fn bare_name(pool: PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    helper(1).await;
    Ok(())
}

mod storage {
    async fn save(value: i32) {}
}

// A nested module's function is not the outer one.
async fn outer_name(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    save(1).await;
    Ok(())
}
