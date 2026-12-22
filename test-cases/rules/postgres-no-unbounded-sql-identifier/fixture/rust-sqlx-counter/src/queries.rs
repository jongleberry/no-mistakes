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

fn fixture_validated_query(fixture_table: &str) -> impl Sized {
    let fixture_table = match fixture_table {
        "fixture_items" => "fixture_items",
        "fixture_orders" => "fixture_orders",
        _ => panic!("unknown table"),
    };
    ::sqlx::query(&format!("SELECT id FROM {}", fixture_table))
}

async fn validated_match_and_reassignment(
    db: &::sqlx::PgPool,
    fixture_table: &str,
) -> Result<(), ::sqlx::Error> {
    let validated = match fixture_table {
        "fixture_items" => "fixture_items",
        "fixture_orders" => "fixture_orders",
        _ => panic!("unknown table"),
    };
    ::sqlx::query(&format!("SELECT id FROM {}", validated)).execute(db).await?;
    let mut reassigned = fixture_table;
    reassigned = "fixture_items";
    ::sqlx::query(&format!("SELECT id FROM {}", reassigned)).execute(db).await?;
    fixture_validated_query(fixture_table).execute(db).await?;
    Ok(())
}
