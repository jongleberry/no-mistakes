async fn documented(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    /* deadlock-safe: the caller sorts the ids */
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    Ok(())
}

async fn undocumented(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query("INSERT INTO items (id) SELECT i.id FROM unnest($1::uuid[]) AS i(id) ON CONFLICT (id) DO NOTHING").execute(db).await?;
    Ok(())
}
