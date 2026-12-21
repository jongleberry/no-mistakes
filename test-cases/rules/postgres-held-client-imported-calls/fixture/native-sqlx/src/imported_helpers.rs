use crate::helpers::acquire_elsewhere;
use crate::reexport::acquire_reexported as renamed_helper;

async fn local_safe(_pool: &sqlx::PgPool) {}

fn sync_delegator(pool: &sqlx::PgPool) -> impl std::future::Future<Output = Result<(), sqlx::Error>> + '_ {
    acquire_elsewhere(pool)
}

async fn imported_while_held(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    acquire_elsewhere(pool).await?;
    renamed_helper(pool.clone()).await?;
    helpers::acquire_elsewhere(pool).await?;
    crate::reexport::acquire_reexported(pool).await?;
    let alias = acquire_elsewhere;
    alias(pool).await?;
    let _ = acquire_elsewhere(pool).await?;
    sync_delegator(pool).await?;
    drop(client);
    Ok(())
}

async fn imported_clean_cases(
    pool: &sqlx::PgPool,
    other: &sqlx::PgPool,
) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    acquire_elsewhere(other).await?;
    use_connection(&client).await?;
    local_safe(pool).await;
    self::local_safe(pool).await;
    helpers::log_event().await;
    crate::helpers::log_event().await;
    drop(client);
    acquire_elsewhere(pool).await?;
    Ok(())
}

macro_rules! hidden_acquire {
    ($pool:expr) => {
        $pool.acquire().await?
    };
}

async fn macro_helper(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let _conn = hidden_acquire!(pool);
    Ok(())
}

async fn macro_helper_while_held(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    let client = pool.acquire().await?;
    macro_helper(pool).await?;
    drop(client);
    Ok(())
}
