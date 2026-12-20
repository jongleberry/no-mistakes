async fn change_0(pool: &sqlx::PgPool, mut id: i64, other: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* indirect_0 */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    let mut change = || id = other; change();
    sqlx::query("/* save_0 */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await
}

async fn change_1(pool: &sqlx::PgPool, mut id: i64, keys: &[i64]) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* indirect_1 */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    keys.iter().for_each(|k| id = *k);
    sqlx::query("/* save_1 */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await
}

async fn query_0(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    let fut = async { q = bad; }; fut.await;
    q.execute(pool).await?;
    Ok(())
}

async fn query_1(pool: &sqlx::PgPool, flags: &[bool]) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 3");
    flags.iter().for_each(|_| q = bad);
    q.execute(pool).await?;
    Ok(())
}

async fn query_2(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 4");
    (async || { q = bad; })().await;
    q.execute(pool).await?;
    Ok(())
}

async fn unused(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 7");
    let _change = || { q = bad; };
    q.execute(pool).await?;
    Ok(())
}

async fn forwarded(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 8");
    let mut change = || { q = bad; };
    invoke!(change);
    q.execute(pool).await?;
    Ok(())
}

async fn direct_drop(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 9");
    drop(async { q = bad; });
    q.execute(pool).await?;
    Ok(())
}
