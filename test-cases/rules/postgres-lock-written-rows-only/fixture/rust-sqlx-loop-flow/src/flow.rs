async fn redirect(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut a = pool.begin().await?;
    let mut b = pool.begin().await?;
    sqlx::query("/* prior */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *a).await?;
    sqlx::query("/* prior_write */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *a).await?;
    let mut dest = &mut *a;
    for _ in 0..2 {
        sqlx::query("/* redirected */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *dest).await?;
        dest = &mut *b;
    }
    sqlx::query("/* only_a */ UPDATE items SET value = 2 WHERE id = $1").bind(id).execute(&mut *a).await?;
    a.commit().await
}

async fn shadow(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* shadow */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    let q = sqlx::query("/* outer */ UPDATE items SET value = 1 WHERE id = $1").bind(id);
    for (mut q, _) in [(1, 2)] {
        q = 3;
    }
    q.execute(&mut *tx).await?;
    tx.commit().await
}

fn save(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    drop(async { id = other; });
    sqlx::query("/* saved */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn unchanged(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* dropped */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save(id, 8).execute(&mut *tx).await?;
    tx.commit().await
}
fn change(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    futures::executor::block_on(async { id = other; });
    sqlx::query("/* changed */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn polled(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* executed */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    change(id, 8).execute(&mut *tx).await?;
    tx.commit().await
}

async fn stable(pool: &sqlx::PgPool, id: i64, mut remaining: usize) -> Result<(), sqlx::Error> {
    let mut a = pool.begin().await?;
    let mut dest = &mut *a;
    while remaining > 0 {
        remaining -= 1;
        sqlx::query("/* stable */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *dest).await?;
        dest = &mut *a;
    }
    sqlx::query("/* stable_write */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *a).await?;
    a.commit().await
}
