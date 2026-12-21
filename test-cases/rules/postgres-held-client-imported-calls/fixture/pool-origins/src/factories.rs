fn connect() -> &'static sqlx::PgPool { todo!() }
fn try_connect() -> Result<sqlx::PgPool, Fault> { todo!() }
fn gate() -> Result<Semaphore, Fault> { todo!() }

async fn inferred() {
    let pool: _ = connect();
    let client = pool.acquire().await?;
    courier::send().await;
}

async fn fallible() {
    let pool = try_connect()?;
    let client = pool.acquire().await?;
    courier::send().await;
}

async fn opaque(db: Service) {
    let pool: _ = db.open().await?;
    let client = pool.acquire().await?;
}

async fn other() {
    let limiter = gate()?;
    let permit = limiter.acquire().await?;
    courier::send().await;
}

async fn callback(connect: fn() -> Semaphore) {
    let limiter = connect();
    let permit = limiter.acquire().await?;
    courier::send().await;
}

async fn reassigned(a: &sqlx::PgPool, b: &sqlx::PgPool) {
    let client = a.acquire().await?;
    let mut alias = a.clone();
    alias = b.clone();
    alias.acquire().await?;
    alias = a.clone();
    alias.acquire().await?;
}

async fn shadowed() {
    let connect = remote::create;
    let pool = connect();
    let client = pool.acquire().await?;
    courier::send().await;
}
