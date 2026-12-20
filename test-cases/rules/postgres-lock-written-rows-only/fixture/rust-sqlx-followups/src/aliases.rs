async fn read(pool: &sqlx::PgPool, id: i64, flag: bool) -> Result<(), sqlx::Error> {
    let mut a = pool.begin().await?;
    let mut b = pool.begin().await?;
    sqlx::query("/* lock */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *a).await?;
    sqlx::query("/* save */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *a).await?;
    let mut dest = &mut *a;
    if flag { dest = &mut *b; }
    sqlx::query("/* extra */ SELECT 1").execute(&mut *dest).await?;
    a.commit().await
}

async fn write(pool: &sqlx::PgPool, id: i64, flag: bool) -> Result<(), sqlx::Error> {
    let mut a = pool.begin().await?;
    let mut b = pool.begin().await?;
    sqlx::query("/* lock */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *a).await?;
    sqlx::query("/* save */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *a).await?;
    let mut dest = &mut *a;
    if flag { dest = &mut *b; }
    sqlx::query("/* extra */ UPDATE items SET value = 2").execute(&mut *dest).await?;
    a.commit().await
}

async fn redirect(pool: &sqlx::PgPool, id: i64, flag: bool) -> Result<(), sqlx::Error> {
    let mut a = pool.begin().await?;
    let mut b = pool.begin().await?;
    sqlx::query("/* lock */ SELECT id FROM items WHERE id = $1 FOR UPDATE").bind(id).fetch_one(&mut *a).await?;
    sqlx::query("/* save */ UPDATE items SET value = 1 WHERE id = $1").bind(id).execute(&mut *a).await?;
    let mut dest = &mut *a;
    while flag { dest = &mut *b; break; }
    a.commit().await
}
