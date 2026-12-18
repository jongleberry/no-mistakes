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

fn indexed(id: i64, parent: Option<i64>) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    let mut flags = [false; 100];
    flags[id as usize] = true;
    if let Some(ref mut copy) = Some(id) { *copy = 3; }
    if let Some(mut id) = parent { let ref mut key = id; *key = 9; }
    for mut id in [1, 2] { id += 1; }
    let mut iter = [3, 4].into_iter();
    while let Some(mut id) = iter.next() { id += 1; }
    sqlx::query("UPDATE items SET parent_id = $1 WHERE id = $2")
        .bind(match parent { Some(id) => id, None => 0 })
        .bind(id)
}

fn arm(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    match id { ref mut id => *id = 9 }
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn nested(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    { let ref mut id = id; *id = 9; }
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn conditional(mut id: i64) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    if let ref mut key = id { *key = 9; }
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn computed(mut id: Option<i64>) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    let ref mut key = *id.as_mut().unwrap(); *key += 1;
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn explicit(mut id: Option<i64>) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    let key = &mut *id.as_mut().unwrap(); *key += 1;
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn alias(mut id: Option<i64>) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
    if let Some(id) = id.as_mut() { *id += 1; }
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

async fn run(pool: sqlx::PgPool, mut id: i64) -> Result<(), sqlx::Error> {
    let optional = Some(id);
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    tuple(id, 9).execute(&mut *tx).await?;
    later(id).execute(&mut *tx).await?;
    arm(id).execute(&mut *tx).await?;
    nested(id).execute(&mut *tx).await?;
    conditional(id).execute(&mut *tx).await?;
    computed(optional).execute(&mut *tx).await?;
    explicit(optional).execute(&mut *tx).await?;
    alias(optional).execute(&mut *tx).await?;
    indexed(id, None).execute(&mut *tx).await?;
    earlier(id).execute(&mut *tx).await?;
    sqlx::query("UPDATE items SET value = 1 WHERE id = $1").persistent({ id = 2; false }).bind(&id).execute(&mut *tx).await?;
    tx.commit().await
}
