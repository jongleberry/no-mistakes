use crate::external::Settings;
use sqlx::PgPool;
use std::sync::Arc;

struct Limiter;

struct Store {
    pool: PgPool,
    replica: PgPool,
    limiter: Limiter,
}

struct App {
    store: Arc<Store>,
}

impl Store {
    async fn twice(&self) -> Result<(), sqlx::Error> {
        let client = self.pool.acquire().await?;
        self.pool.acquire().await?;
        Ok(())
    }

    async fn bound_then_field(&self) -> Result<(), sqlx::Error> {
        let pool = &self.pool;
        let client = pool.acquire().await?;
        self.pool.clone().acquire().await?;
        Ok(())
    }

    async fn read_and_write(&self) -> Result<(), sqlx::Error> {
        let client = self.pool.acquire().await?;
        self.replica.acquire().await?;
        Ok(())
    }

    async fn limited(&self) -> Result<(), sqlx::Error> {
        let client = self.pool.acquire().await?;
        self.limiter.acquire().await;
        Ok(())
    }
}

async fn through_parameter(app: &App) -> Result<(), sqlx::Error> {
    let client = app.store.pool.acquire().await?;
    app.store.pool.acquire().await?;
    Ok(())
}

async fn from_another_file(settings: Settings) -> Result<(), sqlx::Error> {
    settings.pool.acquire().await?;
    Ok(())
}
