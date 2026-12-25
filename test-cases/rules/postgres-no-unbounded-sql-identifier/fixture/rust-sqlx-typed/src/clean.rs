async fn separate_as(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    builder.push_bind(fixture_name);
    let _rows: Vec<Row> = builder.build_query_as().fetch_all(db).await?;
    Ok(())
}

async fn chained_scalar(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    builder.push_bind(fixture_name).build_query_scalar::<i64>().fetch_one(db).await?;
    Ok(())
}

async fn in_place_as(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ")
        .push_bind(fixture_name)
        .build_query_as::<Row>()
        .fetch_all(db)
        .await?;
    Ok(())
}

async fn saved_scalar(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    let query = builder.push_bind(fixture_name).build_query_scalar::<i64>();
    query.fetch_one(db).await?;
    Ok(())
}

async fn streamed_as(db: &::sqlx::PgPool, fixture_name: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM fixture_items WHERE name = ");
    builder.push_bind(fixture_name).build_query_as::<Row>().fetch(db).try_next().await?;
    Ok(())
}

// Not sqlx's builder, although the method names match.
async fn other_type(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut pipeline = Pipeline::new("SELECT id FROM ");
    pipeline.push(fixture_table);
    pipeline.build_query_as::<Row>().fetch_all(db).await?;
    Pipeline::new(fixture_table).build_query_scalar::<i64>().fetch_one(db).await?;
    Ok(())
}
