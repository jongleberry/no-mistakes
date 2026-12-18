async fn switched(pool: sqlx::PgPool, id: i64, cond: bool) -> Result<(), sqlx::Error> {
    let first = pool.begin().await?;
    let mut dest = &mut *first;
    let second = pool.begin().await?;
    sqlx::query("SELECT id FROM switch_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *second)
        .await?;
    if cond {
        dest = &mut *second;
    }
    sqlx::query("UPDATE switch_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *dest)
        .await?;
    Ok(())
}
async fn agreed(pool: sqlx::PgPool, id: i64, cond: bool) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    let mut dest = &mut *tx;
    sqlx::query("SELECT id FROM both_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *dest)
        .await?;
    if cond {
        dest = &mut *tx;
    } else {
        dest = &mut *tx;
    }
    sqlx::query("UPDATE both_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *dest)
        .await?;
    Ok(())
}
async fn canceled(pool: sqlx::PgPool, id: i64, canceled: bool) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM cancel_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if canceled {
        return Ok(());
    }
    sqlx::query("UPDATE cancel_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
async fn pending(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM pending_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    let _pending = async {
        sqlx::query("UPDATE pending_items SET value = 1 WHERE id = $1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        Ok::<(), sqlx::Error>(())
    };
    Ok(())
}
async fn bumped(pool: sqlx::PgPool, mut id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM bump_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    id += 1;
    sqlx::query("UPDATE bump_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
fn save_shadow(id: i64) -> impl Sized {
    let id = id + 1;
    sqlx::query("UPDATE shadow_items SET value = 1 WHERE id = $1").bind(id)
}
async fn shadowed(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM shadow_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    save_shadow(id).execute(&mut *tx).await?;
    Ok(())
}
fn load_repeat(id: i64) -> impl Sized {
    sqlx::query("SELECT id FROM repeat_items WHERE id = $1").bind(id)
}
async fn repeated(pool: sqlx::PgPool, id: i64) -> Result<(), sqlx::Error> {
    load_repeat(id).fetch_one(&pool).await?;
    load_repeat(id).fetch_one(&pool).await?;
    Ok(())
}
async fn matched(
    pool: sqlx::PgPool,
    mut id: i64,
    next_id: i64,
    use_next: bool,
) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM match_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    match use_next {
        true => id = next_id,
        false => {}
    }
    sqlx::query("UPDATE match_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
async fn conditioned(
    pool: sqlx::PgPool,
    mut id: i64,
    next_id: i64,
    flag: bool,
) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM cond_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    if {
        id = next_id;
        flag
    } {}
    sqlx::query("UPDATE cond_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
async fn scrutinized(
    pool: sqlx::PgPool,
    mut id: i64,
    next_id: i64,
    flag: bool,
) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM scrutinee_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    match {
        id = next_id;
        flag
    } {
        true => {}
        false => {}
    }
    sqlx::query("UPDATE scrutinee_items SET value = 1 WHERE id = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
fn load_branch(id: i64) -> impl Sized {
    sqlx::query("SELECT id FROM branch_items WHERE id = $1").bind(id)
}
async fn branched(
    pool: sqlx::PgPool,
    first_id: i64,
    other_id: i64,
    use_other: bool,
) -> Result<(), sqlx::Error> {
    let mut q = load_branch(first_id);
    if use_other {
        q = load_branch(other_id);
    }
    q.fetch_one(&pool).await?;
    Ok(())
}
async fn inner(pool: sqlx::PgPool, id: i64, bump: bool) -> Result<(), sqlx::Error> {
    let tx = pool.begin().await?;
    sqlx::query("SELECT id FROM inner_items WHERE id = $1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
    {
        let mut id = id + 1;
        if bump {
            id += 1;
        }
        sqlx::query("UPDATE inner_items SET value = 1 WHERE id = $1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}
async fn alternatives(pool: sqlx::PgPool, mut id: i64, keys: Vec<i64>, flag: bool) {
    for key in keys {
        id = key;
    }
    while flag {
        id += 1;
        break;
    }
    let mut q = sqlx::query("SELECT $1 FROM left_items").bind(id);
    if flag {
        q = sqlx::query("SELECT $1 FROM right_items").bind(id);
    }
    let stored = q;
    stored.fetch_one(&pool).await.unwrap();
}

async fn optional(pool: sqlx::PgPool, flag: bool) {
    let mut tx = pool.begin().await.unwrap();
    let mut write = sqlx::query("UPDATE optional_items SET value = 1 WHERE id = $1");
    if flag {
        write = external_builder();
    }
    let stored = write.bind(1);
    stored.execute(&mut *tx).await.unwrap();

    let mut q = sqlx::query("SELECT * FROM initial_items");
    if flag && {
        q = sqlx::query("SELECT * FROM and_items");
        true
    } {}
    if flag || {
        q = sqlx::query("SELECT * FROM or_items");
        true
    } {}
    match flag {
        true if {
            q = sqlx::query("SELECT * FROM guard_items");
            false
        } =>
        {
            ()
        }
        _ => {
            q.fetch_one(&pool).await.unwrap();
        }
    }
}
