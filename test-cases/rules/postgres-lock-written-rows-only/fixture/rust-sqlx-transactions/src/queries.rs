fn load_item(id: &i64) -> impl Sized {
    sqlx::query("/* load_item */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id)
}

fn save_item(id: &i64) -> impl Sized {
    sqlx::query("/* save_item */ UPDATE items SET value = 1 WHERE id = $1").bind(id)
}

fn unused_lock(id: &i64) -> impl Sized {
    sqlx::query("/* unused_lock */ SELECT id FROM unused_items WHERE id = $1 FOR UPDATE").bind(id)
}

async fn same_transaction(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let tx2 = &mut *tx;
    let same_id = &id;
    load_item(&same_id).fetch_one(&mut *tx2).await?;
    save_item(&same_id).execute(&mut *tx).await?;
    Ok(())
}

async fn borrowed(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("/* borrowed_lock */ SELECT id FROM borrowed_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("/* borrowed_write */ UPDATE borrowed_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn different_transaction(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let first = pool.begin().await?;
    let second = pool.begin().await?;
    sqlx::query("/* other_tx */ SELECT id FROM other_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *first)
        .await?;
    sqlx::query("UPDATE other_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *second)
        .await?;
    Ok(())
}

async fn different_key(pool: sqlx::PgPool, left: i64, right: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("/* other_key */ SELECT id FROM keyed_items WHERE id = $1 FOR UPDATE")
        .bind(&left)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE keyed_items SET value = 1 WHERE id = $1")
        .bind(&right)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn never_awaited(id: i64) {
    let _builder = unused_lock(&id);
}

async fn pool_inside_transaction(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let _held = &tx;
    sqlx::query("/* pool_lock */ SELECT id FROM pool_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&pool)
        .await?;
    Ok(())
}

async fn on_connection(conn: &mut sqlx::PgConnection, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("/* conn_lock */ SELECT id FROM conn_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *conn)
        .await?;
    Ok(())
}

async fn dynamic(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, sql: String) -> Result<(), sqlx::Error> {
    sqlx::query(&sql).fetch_one(&mut *tx).await?;
    Ok(())
}

fn shadow(pool: sqlx::PgPool) {
    fn query(sql: &str) -> &str {
        let _pool = pool;
        sql
    }
    let _sql = query("SELECT id FROM shadow_rows WHERE id = 1 FOR UPDATE");
}

async fn missing_comment(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT id FROM noted_items WHERE id = $1")
        .bind(&id)
        .fetch_one(&pool)
        .await?;
    sqlx::query!("/* read_item */ SELECT id FROM items WHERE id = $1")
        .bind(&id)
        .fetch_one(&pool)
        .await?;
    Ok(())
}

async fn committed(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    tx.commit().await?;
    sqlx::query("/* committed_lock */ SELECT id FROM committed_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    Ok(())
}

async fn early_return(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("/* early_lock */ SELECT id FROM early_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    return Ok(());
    #[allow(unreachable_code)]
    sqlx::query("UPDATE early_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
}

async fn dropped(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let tx2 = &mut *tx;
    drop(tx);
    sqlx::query("/* dropped_lock */ SELECT id FROM dropped_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx2)
        .await?;
    sqlx::query("UPDATE dropped_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx2)
        .await?;
    Ok(())
}

async fn format_local_lock_then_write(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    // A format!-composed local keeps its binding identity: the write binds the
    // same locked key inside the same transaction, so nothing is reported.
    let key = format!("{id}");
    sqlx::query("/* format_lock */ SELECT id FROM format_items WHERE key = $1 FOR UPDATE")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("/* format_write */ UPDATE format_items SET value = 1 WHERE key = $1")
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn vec_local_lock_then_write(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let keys = vec![id];
    sqlx::query("/* vec_lock */ SELECT id FROM vec_items WHERE id = $1 FOR UPDATE")
        .bind(&keys)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("/* vec_write */ UPDATE vec_items SET value = 1 WHERE id = $1")
        .bind(&keys)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn compound_key_lock_then_write(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    // The key changes between the lock and the write: `+=` rebinds to a new
    // value, so the write hits a row that was never locked and is reported.
    let mut key = format!("{id}");
    sqlx::query("/* compound_lock */ SELECT id FROM compound_items WHERE key = $1 FOR UPDATE")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    key += "-next";
    sqlx::query("/* compound_write */ UPDATE compound_items SET value = 1 WHERE key = $1")
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn unchanged_key_lock_then_write(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let key = format!("{id}");
    sqlx::query("/* unchanged_lock */ SELECT id FROM unchanged_items WHERE key = $1 FOR UPDATE")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("/* unchanged_write */ UPDATE unchanged_items SET value = 1 WHERE key = $1")
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn loop_compound_key_lock_then_write(pool: sqlx::PgPool, id: i64, rounds: u32) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    // The reassignment inside the loop may run zero or more times: the join
    // cannot prove the write binds the locked key, so it is reported.
    let mut key = format!("{id}");
    sqlx::query("/* loop_compound_lock */ SELECT id FROM loop_compound_items WHERE key = $1 FOR UPDATE")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    let mut round = 0;
    while round < rounds {
        key += "-next";
        round += 1;
    }
    sqlx::query("/* loop_compound_write */ UPDATE loop_compound_items SET value = 1 WHERE key = $1")
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

async fn loop_unchanged_key_lock_then_write(pool: sqlx::PgPool, id: i64, rounds: u32) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let key = format!("{id}");
    sqlx::query("/* loop_unchanged_lock */ SELECT id FROM loop_unchanged_items WHERE key = $1 FOR UPDATE")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
    let mut round = 0;
    while round < rounds {
        round += 1;
    }
    sqlx::query("/* loop_unchanged_write */ UPDATE loop_unchanged_items SET value = 1 WHERE key = $1")
        .bind(&key)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
