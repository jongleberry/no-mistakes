use sqlx::Row;
async fn read(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 OFFSET 2")
        .try_map(|r: sqlx::postgres::PgRow| r.try_get::<i32, _>(0))
        .fetch_all(pool).await?;
    sqlx::query("SELECT 1 OFFSET 2").fetch_all(pool).await?;
    let text = "SELECT 1 OFFSET 2";
    sqlx::query(text).fetch_all(pool).await?;
    Ok(())
}

async fn mapped(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 OFFSET 2").map(|_| ()).fetch_all(pool).await?;
    Ok(())
}
