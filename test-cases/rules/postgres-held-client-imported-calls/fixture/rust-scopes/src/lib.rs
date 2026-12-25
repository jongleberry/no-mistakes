use sqlx::PgPool;

struct Worker;

impl Worker {
    async fn twice(pool: &PgPool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    async fn distinct(first: &PgPool, second: &PgPool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

mod nested {
    use sqlx::PgPool;

    pub async fn twice(pool: &PgPool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    pub async fn distinct(first: &PgPool, second: &PgPool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

struct Service {
    pool: shared::Database,
}

impl Service {
    fn pool(&self) -> &shared::Database {
        &self.pool
    }
}

async fn unknown_field(service: &Service) {
    service.pool.acquire().await;
    service.pool.acquire().await;
}

async fn unknown_method(service: &Service) {
    service.pool().acquire().await;
    service.pool().acquire().await;
}

struct Gates {
    permits: tokio::sync::Semaphore,
}

impl Gates {
    fn permits(&self) -> &tokio::sync::Semaphore {
        &self.permits
    }
}

async fn clean_field(gates: &Gates) {
    gates.permits.acquire().await;
    gates.permits.acquire().await;
}

async fn clean_method(gates: &Gates) {
    gates.permits().acquire().await;
    gates.permits().acquire().await;
}

use shared::Database;
fn open() -> Database { todo!() }

async fn unknown_constructor() {
    open().acquire().await;
    open().acquire().await;
}

async fn clean_constructor() {
    tokio::sync::Semaphore::new(1).acquire().await;
    tokio::sync::Semaphore::new(1).acquire().await;
}

impl Worker {
    async fn clean(_pool: &PgPool) {}

    async fn clean_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::clean(pool).await;
        Worker::clean(pool).await;
    }
}

impl Worker {
    async fn acquires(pool: &PgPool) {
        pool.acquire().await;
    }

    async fn acquiring_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::acquires(pool).await;
        Worker::acquires(pool).await;
    }
}
