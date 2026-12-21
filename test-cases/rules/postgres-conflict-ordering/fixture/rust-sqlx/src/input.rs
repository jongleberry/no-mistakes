async fn run(db: &::sqlx::PgPool, dynamic: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("UPDATE items SET note = $1").bind(dynamic).execute(db).await?;
    ::sqlx::query("UPDATE items SET created_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE missing.items SET created_at = now()").execute(db).await?;
    ::sqlx::query("UPDATE orders AS o SET details = jsonb_build_object('accountId', $1)").execute(db).await?;
    ::sqlx::query("UPDATE missing.orders AS o SET details = jsonb_build_object('accountId', $1)").execute(db).await?;
    tokio::try_join!(sqlx::query("INSERT INTO items (id) VALUES ($1)").execute(db))?;
    custom!(fetch => sqlx::query("SELECT 1").execute(db));
    crate::other::query("INSERT INTO items (id, created_at) VALUES ($1, now())");
    tokio::try_join!(sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").execute(db))?;
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ORDER BY i.id ON CONFLICT (id) DO NOTHING").execute(db).await?;
    ::sqlx::query("INSERT INTO missing.items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    crate::other::query("CREATE TRIGGER skipped BEFORE INSERT ON items FOR EACH ROW EXECUTE FUNCTION audit()");
    ::sqlx::query("INSERT INTO items (id) VALUES ($1) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    ::sqlx::query("CREATE TRIGGER live BEFORE INSERT ON items FOR EACH ROW EXECUTE FUNCTION audit()").execute(db).await?;
    ::sqlx::query("INSERT INTO items (id) VALUES ($1) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    Ok(())
}
