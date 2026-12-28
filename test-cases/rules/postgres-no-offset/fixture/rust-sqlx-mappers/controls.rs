async fn controls(pool: &sqlx::PgPool, choose: bool) -> Result<(), sqlx::Error> {
    let mut mutable = "SELECT 1 OFFSET 2";
    if choose {
        mutable = "SELECT 1";
    }
    sqlx::query(mutable).fetch_all(pool).await?;
    let shadow = "SELECT 1";
    let shadow = "SELECT 1 OFFSET 2";
    sqlx::query(shadow).fetch_all(pool).await?;
    let branch;
    if choose {
        branch = "SELECT 1";
    } else {
        branch = "SELECT 1 OFFSET 2";
    }
    sqlx::query(branch).fetch_all(pool).await?;
    Ok(())
}
