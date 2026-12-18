fn change(id: &mut i64) -> i64 {
    *id += 1;
    *id
}

fn tuple(mut id: i64, other: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    (id, _) = (other, 0);
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").persistent(false).bind(id)
}

fn later(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    sqlx::query("UPDATE items SET value = $2 WHERE id = $1").bind(id).bind(change(&mut id))
}

fn earlier(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    sqlx::query("UPDATE items SET value = $1 WHERE id = $2").bind(change(&mut id)).bind(id)
}

async fn run(pool: sqlx::PgPool, mut id: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    tuple(id, 9).execute(&mut *tx).await?;
    later(id).execute(&mut *tx).await?;
    earlier(id).execute(&mut *tx).await?;
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").persistent({ id = 2; false }).bind(&id).execute(&mut *tx).await?;
    tx.commit().await
}
