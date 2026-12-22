async fn run_writes(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("UPDATE items SET created_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE missing.items SET created_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE public.scoped_items SET computed_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE missing.scoped_items SET computed_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE items SET note = $1").bind(dynamic).execute(db).await?;
    crate::other::query("UPDATE items SET created_at = now()");
    ::sqlx::query(dynamic).execute(db).await?;
    Ok(())
}

async fn run_json(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("UPDATE orders AS o SET details = jsonb_build_object('accountId', $1)").execute(db).await?;
    ::sqlx::query("UPDATE public.orders AS o SET account_id = $1, details = jsonb_build_object('accountId', $1)").execute(db).await?;
    ::sqlx::query("UPDATE missing.orders AS o SET account_id = $1, details = jsonb_build_object('accountId', $1)").execute(db).await?;
    ::sqlx::query("INSERT INTO missing.orders VALUES ($1, $2, '{\"accountId\":\"a1\"}'::jsonb)").execute(db).await?;
    ::sqlx::query("UPDATE orders AS o SET extra = jsonb_build_object('accountId', $1)").execute(db).await?;
    ::sqlx::query("UPDATE missing.orders AS o SET extra = jsonb_build_object('accountId', $1)").execute(db).await?;
    Ok(())
}
