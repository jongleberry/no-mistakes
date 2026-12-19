fn save_invoked(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    (|| { id = other; })();
    sqlx::query("/* save_invoked */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn invoked(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_invoked */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_invoked(id, 9).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_dropped(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    let change = || { id = other; }; drop(change);
    sqlx::query("/* save_dropped */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn dropped(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_dropped */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_dropped(id, 9).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_nested(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    if let Some(id) = Some(other) { dbg!(id); }
    sqlx::query("/* save_nested */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn nested(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_nested */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_nested(id, 9).execute(&mut *tx).await?;
    tx.commit().await
}

fn save_shadow(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    let id = other;
    sqlx::query("/* save_shadow */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn shadow(pool: &sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_shadow */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    save_shadow(id, 9).execute(&mut *tx).await?;
    tx.commit().await
}
