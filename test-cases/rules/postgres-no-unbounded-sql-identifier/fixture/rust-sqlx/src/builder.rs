async fn builder_identifier(
    db: &::sqlx::PgPool,
    fixture_table: &str,
    fixture_id: i64,
) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table).push(" WHERE id = ").push_bind(fixture_id);
    builder.build().execute(db).await?;
    Ok(())
}

async fn builder_bind_only(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE fixture_name = ");
    builder.push_bind(fixture_table);
    builder.build().execute(db).await?;
    Ok(())
}

async fn builder_unknown_fragment(db: &::sqlx::PgPool, fragment: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items ");
    builder.push(fragment);
    builder.build().execute(db).await?;
    Ok(())
}
