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

fn fixture_validated_query<'q>(
    sql: &'q str,
) -> ::sqlx::query::Query<'q, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query(sql)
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
    let helper_validated = match fixture_table {
        "fixture_items" => "fixture_items",
        "fixture_orders" => "fixture_orders",
        _ => panic!("unknown table"),
    };
    let helper_sql = format!("SELECT id FROM {}", helper_validated);
    fixture_validated_query(helper_sql.as_str()).execute(db).await?;
    Ok(())
}

async fn sort_direction_validated(db: &::sqlx::PgPool, fixture_direction: &str) -> Result<(), ::sqlx::Error> {
    let validated = match fixture_direction {
        "ASC" => "ASC",
        _ => "DESC",
    };
    let fixture_sql = format!("SELECT id FROM fixture_items ORDER BY name {}", validated);
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn assert_sql_safe_literal(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(::sqlx::AssertSqlSafe("SELECT id FROM fixture_items".to_owned())).execute(db).await?;
    Ok(())
}

fn fixture_opaque_sql() -> String {
    vec!["SELECT", "1"].join(" ")
}

async fn opaque_assignment_in_if_bounded(db: &::sqlx::PgPool, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = "SELECT id FROM fixture_items".to_owned();
    if fixture_flag {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_assignment_in_else_bounded(db: &::sqlx::PgPool, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = String::new();
    if fixture_flag {
        fixture_sql = "SELECT id FROM fixture_items".to_owned();
    } else {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_match_arm_bounded(db: &::sqlx::PgPool, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let fixture_sql = match fixture_flag {
        true => "SELECT id FROM fixture_items".to_owned(),
        false => fixture_opaque_sql(),
    };
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_assignment_in_loop_bounded(db: &::sqlx::PgPool, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = "SELECT id FROM fixture_items".to_owned();
    while fixture_flag {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}
