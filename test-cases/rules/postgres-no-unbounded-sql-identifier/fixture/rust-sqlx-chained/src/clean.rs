async fn bound_value(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    builder.push_bind(fixture_name).build().execute(db).await?;
    Ok(())
}

async fn temporary_bound(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ")
        .push_bind(fixture_name)
        .push(" AND active")
        .build()
        .execute(db)
        .await?;
    Ok(())
}

async fn bounded_type(db: &::sqlx::PgPool, fixture_limit: i64) -> Result<(), ::sqlx::Error> {
    ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items LIMIT ")
        .push(fixture_limit)
        .build()
        .execute(db)
        .await?;
    Ok(())
}

async fn saved_bound(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    let query = builder.push_bind(fixture_name).build();
    query.execute(db).await?;
    Ok(())
}

// Not sqlx's builder, although the method names match.
async fn other_builder(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    Pipeline::new("SELECT id FROM ")
        .push(fixture_table)
        .build()
        .execute(db)
        .await?;
    Ok(())
}
