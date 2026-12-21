async fn shadow(pool: &sqlx::PgPool, use_primary: bool) {
    let pool = match use_primary {
        true => pool,
        false => storage::fallback(),
    };
    pool.acquire().await;
}

async fn alternatives(primary: bool) {
    let selected = if primary { open() } else { fallback() };
    selected.acquire().await;
    let scoped = { open() };
    scoped.acquire().await;
    let grouped = (open());
    grouped.acquire().await;
    let borrowed = &open();
    borrowed.acquire().await;
    let generated = make_pool!();
    generated.acquire().await;
}

async fn controls(pool: &sqlx::PgPool) {
    let alias = (&pool);
    alias.acquire().await;
    let pool = 42;
    pool.acquire().await;
}
