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

async fn hidden(pool: &sqlx::PgPool) {
    let outer = "SELECT 1";
    tokio::join!(async {
        let outer = "SELECT 1 OFFSET 2";
        sqlx::query(outer).fetch_all(pool).await
    });
    let c = "SELECT 1 OFFSET 2";
    {
        const c: &str = "SELECT 1";
        sqlx::query(c).fetch_all(pool).await.unwrap();
    }
    let s = "SELECT 1";
    {
        static s: &str = "SELECT 1 OFFSET 2";
        sqlx::query(s).fetch_all(pool).await.unwrap();
    }
    let imported = "SELECT 1";
    {
        use crate::queries::SQL as imported;
        sqlx::query(imported).fetch_all(pool).await.unwrap();
    }
    let opaque = "SELECT 1";
    rebind!(opaque);
    sqlx::query(opaque).fetch_all(pool).await.unwrap();
}

async fn reverse(pool: &sqlx::PgPool) {
    let sql = "SELECT 1 OFFSET 2";
    tokio::join!(async {
        let sql = "SELECT 1";
        sqlx::query(sql).fetch_all(pool).await
    });
}

async fn wildcard(pool: &sqlx::PgPool) {
    let sql = "SELECT 1";
    {
        use crate::queries::*;
        ::sqlx::query(sql).fetch_all(pool).await;
    }
}
