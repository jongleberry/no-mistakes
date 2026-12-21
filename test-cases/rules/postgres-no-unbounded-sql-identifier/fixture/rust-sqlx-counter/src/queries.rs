async fn opaque_and_bound_values(
    db: &::sqlx::PgPool,
    fixture_sql: &str,
    fixture_table: &str,
) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(fixture_sql).bind(fixture_table).execute(db).await?;
    ::sqlx::query("SELECT id FROM fixture_items WHERE fixture_name = $1")
        .bind(fixture_table)
        .execute(db)
        .await?;
    Ok(())
}

fn fixture_table() -> &'static str {
    "fixture_items"
}

async fn literal_and_builder_values(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let table = fixture_table();
    ::sqlx::query(&format!("SELECT id FROM {} WHERE fixture_name = $1", table))
        .bind(fixture_name)
        .execute(db)
        .await?;
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE fixture_name = ");
    builder.push_bind(fixture_name);
    builder.build().execute(db).await?;
    Ok(())
}
