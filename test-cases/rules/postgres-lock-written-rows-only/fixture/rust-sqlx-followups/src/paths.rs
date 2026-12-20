async fn returning(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    match flag { true => { q = bad; return Ok(()); } _ => {} }
    q.execute(pool).await?;
    Ok(())
}

async fn continuing(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    match flag { true => { q = bad; } _ => {} }
    q.execute(pool).await?;
    Ok(())
}

async fn pattern(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    match Some(sqlx::query("/* inner */ SELECT 3")) { Some(mut q) => { q = bad; drop(q); } _ => {} }
    q.execute(pool).await?;
    Ok(())
}

async fn closure(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    let change = || { q = bad; }; drop(change);
    q.execute(pool).await?;
    Ok(())
}

async fn future(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    let change = async { q = bad; }; drop(change);
    q.execute(pool).await?;
    Ok(())
}

async fn looped(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    while flag { q = bad; break; }
    q.execute(pool).await?;
    Ok(())
}

async fn called(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    (|| { q = bad; })();
    q.execute(pool).await?;
    Ok(())
}

async fn polled(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    (async { q = bad; }).await;
    q.execute(pool).await?;
    Ok(())
}

async fn guarded(pool: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query("/* ok */ SELECT 1");
    let bad = sqlx::query("SELECT 2");
    match Some(sqlx::query("/* inner */ SELECT 3")) { Some(mut q) if flag => { q = bad; drop(q); } _ => {} }
    q.execute(pool).await?;
    Ok(())
}
