async fn named_builder(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table).build().execute(db).await?;
    Ok(())
}

async fn temporary_builder(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::QueryBuilder::new("SELECT id FROM ")
        .push(fixture_table)
        .push(" WHERE id = ")
        .push_bind(1_i64)
        .build()
        .execute(db)
        .await?;
    Ok(())
}

async fn constructor_text(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::QueryBuilder::<::sqlx::Postgres>::new(format!("SELECT id FROM {fixture_table}"))
        .build()
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn saved_query(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    let query = builder.push(fixture_table).build();
    query.execute(db).await?;
    Ok(())
}

async fn streamed(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table).build().fetch(db).try_next().await?;
    Ok(())
}
