async fn ignored(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("UPDATE items SET created_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE orders AS o SET details = jsonb_build_object('accountId', $1)").execute(db).await?;
    Ok(())
}
