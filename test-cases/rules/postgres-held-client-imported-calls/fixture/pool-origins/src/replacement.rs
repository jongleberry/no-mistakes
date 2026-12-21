fn open() -> sqlx::PgPool { todo!() }

async fn qualified() {
    let open = storage::open;
    let pool = self::open();
    let client = pool.acquire().await?;
    courier::send().await;
}

async fn replacement() {
    let mut pool: sqlx::PgPool = storage::open().await?;
    let old = pool.clone();
    pool = storage::reopen().await?;
    let client = pool.acquire().await?;
    courier::send().await;
    old.acquire().await?;
}

async fn shadow() {
    let pool: sqlx::PgPool = open();
    let mut pool = storage::open().await?;
    pool = storage::reopen().await?;
    pool.acquire().await?;
}

async fn aliases(a: &sqlx::PgPool, b: &sqlx::PgPool) {
    let mut pool: sqlx::PgPool = a.clone();
    let client = a.acquire().await?;
    pool = b.clone();
    pool.acquire().await?;
    pool = a.clone();
    pool.acquire().await?;
}
