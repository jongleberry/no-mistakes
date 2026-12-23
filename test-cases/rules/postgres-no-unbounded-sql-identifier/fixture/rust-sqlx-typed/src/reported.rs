async fn separate_as(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table);
    let _rows: Vec<Row> = builder.build_query_as().fetch_all(db).await?;
    Ok(())
}

async fn separate_scalar(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table);
    let _id = builder.build_query_scalar::<i64>().fetch_one(db).await?;
    Ok(())
}

async fn chained_as(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table).build_query_as::<Row>().fetch_optional(db).await?;
    Ok(())
}

async fn in_place_scalar(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let _id: i64 = ::sqlx::QueryBuilder::new("SELECT id FROM ")
        .push(fixture_table)
        .build_query_scalar()
        .fetch_one(db)
        .await?;
    Ok(())
}

async fn saved_as(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table);
    let query = builder.build_query_as::<Row>();
    query.fetch_all(db).await?;
    Ok(())
}

async fn assigned_scalar(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    let query;
    query = builder.push(fixture_table).build_query_scalar::<i64>();
    query.fetch_one(db).await?;
    Ok(())
}

async fn streamed_as(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut builder = ::sqlx::QueryBuilder::new("SELECT id FROM ");
    builder.push(fixture_table).build_query_as::<Row>().fetch(db).try_next().await?;
    Ok(())
}
