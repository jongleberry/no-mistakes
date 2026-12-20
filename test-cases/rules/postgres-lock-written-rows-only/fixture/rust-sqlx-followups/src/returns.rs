async fn invoked(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 10");
    (|| match flag {
        true => { q = bad; return; }
        false => {}
    })();
    q.execute(pool).await?;
    Ok(())
}

async fn awaited(pool: &sqlx::PgPool, flag: bool, mut id: i64, other: i64) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("/* lock_async */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *tx).await?;
    async {
        match flag {
            true => { id = other; return; }
            false => {}
        }
    }.await;
    sqlx::query("/* save_async */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await
}

async fn leaves_function(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 11");
    match flag {
        true => { q = bad; return Ok(()); }
        false => {}
    }
    q.execute(pool).await?;
    Ok(())
}

async fn both_return(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    (|| match flag {
        true => { return; }
        false => { q = sqlx::query("SELECT 12"); return; }
    })();
    q.execute(pool).await?;
    Ok(())
}
