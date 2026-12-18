fn save_replace(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    id = other;
    sqlx::query("/* save_replace */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn replace(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_replace */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_replace(id, 9).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_increment(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    id += 1;
    sqlx::query("/* save_increment */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn increment(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_increment */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_increment(id).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_borrow(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    change(&mut id);
    sqlx::query("/* save_borrow */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn borrow(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_borrow */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_borrow(id).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_unchanged(id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    sqlx::query("/* save_unchanged */ UPDATE items SET value = 1 WHERE id = $1").persistent(false).bind(id)
}

async fn unchanged(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_unchanged */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_unchanged(id).execute(&mut *tx).await?;
    tx.commit().await
}

fn change(id: &mut i64) { *id += 1; }
