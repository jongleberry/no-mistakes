use futures::{StreamExt, TryStreamExt};

async fn queries(pool: sqlx::PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(&pool).await?;
    sqlx::query("SELECT 1").persistent(false).execute(&pool).await?;
    let _ = sqlx::query("SELECT 2").fetch(&pool).next().await;
    let _ = sqlx::query("SELECT 3").fetch(&pool).try_next().await?;
    drop(sqlx::query("SELECT 4").fetch(&pool));
    drop(sqlx::query("SELECT 5").persistent(false));
    Ok(())
}
