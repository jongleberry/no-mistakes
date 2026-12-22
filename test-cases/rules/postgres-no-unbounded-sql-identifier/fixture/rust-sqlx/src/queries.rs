async fn parameter_identifier(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM {}", fixture_table)).execute(db).await?;
    Ok(())
}

async fn environment_identifier(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    let fixture_schema = ::std::env::var("FIXTURE_SCHEMA").unwrap();
    let fixture_sql = "SELECT id FROM ".to_owned() + fixture_schema.as_str() + ".fixture_items";
    ::sqlx::query(fixture_sql.as_str()).execute(db).await?;
    Ok(())
}

fn fixture_query(fixture_table: &str) -> impl Sized {
    ::sqlx::query(&format!("SELECT id FROM {}", fixture_table))
}

async fn helper_identifier(db: &::sqlx::PgPool, caller_table: &str) -> Result<(), ::sqlx::Error> {
    fixture_query(caller_table).execute(db).await?;
    Ok(())
}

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

fn fixture_limited(fixture_table: &str, fixture_limit: &str) -> impl Sized {
    ::sqlx::query(&format!(
        "SELECT id FROM {} WHERE fixture_name = $1 LIMIT {}",
        fixture_table, fixture_limit
    ))
}

async fn helper_limit_then_table(db: &::sqlx::PgPool, caller_table: &str, caller_limit: &str) -> Result<(), ::sqlx::Error> {
    fixture_limited("fixture_items", caller_limit).execute(db).await?;
    fixture_limited(caller_table, "10").execute(db).await?;
    Ok(())
}

async fn helper_table_then_limit(db: &::sqlx::PgPool, caller_table: &str, caller_limit: &str) -> Result<(), ::sqlx::Error> {
    fixture_limited(caller_table, "10").execute(db).await?;
    fixture_limited("fixture_items", caller_limit).execute(db).await?;
    Ok(())
}

async fn pushed_identifier(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = "SELECT id FROM ".to_owned();
    fixture_sql.push_str(fixture_table);
    ::sqlx::query(fixture_sql.as_str()).execute(db).await?;
    Ok(())
}
