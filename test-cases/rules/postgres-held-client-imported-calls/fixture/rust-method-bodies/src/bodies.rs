use crate::external::Remote;
use sqlx::PgPool;

async fn free_function(pool: PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    pool.acquire().await?;
    Ok(())
}

struct Service {
    pool: PgPool,
}

impl Service {
    async fn method(&self, pool: PgPool) -> Result<(), sqlx::Error> {
        let client = pool.acquire().await?;
        pool.acquire().await?;
        Ok(())
    }
}

trait Jobs {
    async fn default_body(&self, pool: PgPool) -> Result<(), sqlx::Error> {
        let client = pool.acquire().await?;
        pool.acquire().await?;
        Ok(())
    }
}

mod nested {
    use super::*;

    async fn in_module(pool: PgPool) -> Result<(), sqlx::Error> {
        let client = pool.acquire().await?;
        pool.acquire().await?;
        Ok(())
    }
}

async fn bound_receiver(remote: Remote) -> Result<(), sqlx::Error> {
    let pool = &remote.pool;
    pool.acquire().await?;
    Ok(())
}

async fn inline_field(remote: Remote) -> Result<(), sqlx::Error> {
    remote.pool.acquire().await?;
    Ok(())
}

async fn inline_method(service: Service) -> Result<(), sqlx::Error> {
    service.pool().acquire().await?;
    Ok(())
}
