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

fn fixture_query<'q>(
    sql: &'q str,
) -> ::sqlx::query::Query<'q, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query(sql)
}

async fn helper_identifier(db: &::sqlx::PgPool, caller_table: &str) -> Result<(), ::sqlx::Error> {
    let caller_sql = format!("SELECT id FROM {}", caller_table);
    fixture_query(caller_sql.as_str()).execute(db).await?;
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

fn fixture_limited<'q>(
    sql: &'q str,
) -> ::sqlx::query::Query<'q, ::sqlx::Postgres, ::sqlx::postgres::PgArguments> {
    ::sqlx::query(sql)
}

async fn helper_limit_then_table(db: &::sqlx::PgPool, caller_table: &str, caller_limit: &str) -> Result<(), ::sqlx::Error> {
    let fixture_sql = format!(
        "SELECT id FROM {} WHERE fixture_name = $1 LIMIT {}",
        "fixture_items", caller_limit
    );
    fixture_limited(fixture_sql.as_str()).execute(db).await?;
    let fixture_sql = format!(
        "SELECT id FROM {} WHERE fixture_name = $1 LIMIT {}",
        caller_table, "10"
    );
    fixture_limited(fixture_sql.as_str()).execute(db).await?;
    Ok(())
}

async fn helper_table_then_limit(db: &::sqlx::PgPool, caller_table: &str, caller_limit: &str) -> Result<(), ::sqlx::Error> {
    let fixture_sql = format!(
        "SELECT id FROM {} WHERE fixture_name = $1 LIMIT {}",
        caller_table, "10"
    );
    fixture_limited(fixture_sql.as_str()).execute(db).await?;
    let fixture_sql = format!(
        "SELECT id FROM {} WHERE fixture_name = $1 LIMIT {}",
        "fixture_items", caller_limit
    );
    fixture_limited(fixture_sql.as_str()).execute(db).await?;
    Ok(())
}

async fn pushed_identifier(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = "SELECT id FROM ".to_owned();
    fixture_sql.push_str(fixture_table);
    ::sqlx::query(fixture_sql.as_str()).execute(db).await?;
    Ok(())
}

async fn integer_year_partition(db: &::sqlx::PgPool, fixture_year: u32) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM fixture_events_{}", fixture_year)).execute(db).await?;
    Ok(())
}

async fn bool_flag_partition(db: &::sqlx::PgPool, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM fixture_items_{}", fixture_flag)).execute(db).await?;
    Ok(())
}

async fn reference_year_partition(db: &::sqlx::PgPool, fixture_year: &u32) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM fixture_events_{}", fixture_year)).execute(db).await?;
    Ok(())
}

async fn option_year_partition(db: &::sqlx::PgPool, fixture_year: Option<u32>) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM fixture_events_{:?}", fixture_year)).execute(db).await?;
    Ok(())
}

async fn executor_names_stay_selected(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(&format!("SELECT id FROM {}", fixture_table)).execute(db).await?;
    Ok(())
}

async fn executor_names_unselected_query_as(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query_as::<_, (i64,)>(format!("SELECT id FROM {}", fixture_table).as_str()).execute(db).await?;
    Ok(())
}

async fn executor_names_unselected_query_scalar(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query_scalar::<_, i64>(format!("SELECT id FROM {}", fixture_table).as_str()).execute(db).await?;
    Ok(())
}

fn fixture_query_as<'q>(
    sql: &'q str,
) -> ::sqlx::query::QueryAs<'q, ::sqlx::Postgres, (i64,), ::sqlx::postgres::PgArguments> {
    ::sqlx::query_as(sql)
}

async fn helper_query_as_unselected(db: &::sqlx::PgPool, caller_table: &str) -> Result<(), ::sqlx::Error> {
    let caller_sql = format!("SELECT id FROM {}", caller_table);
    fixture_query_as(caller_sql.as_str()).execute(db).await?;
    Ok(())
}

async fn sort_direction_beside_table(
    db: &::sqlx::PgPool,
    fixture_table: &str,
    fixture_direction: &str,
) -> Result<(), ::sqlx::Error> {
    let fixture_sql = format!("SELECT id FROM {} ORDER BY name {}", fixture_table, fixture_direction);
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn assert_sql_safe_wrapper(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    ::sqlx::query(::sqlx::AssertSqlSafe(format!("SELECT id FROM {}", fixture_table))).execute(db).await?;
    Ok(())
}

async fn assert_sql_safe_through_local(db: &::sqlx::PgPool, fixture_table: &str) -> Result<(), ::sqlx::Error> {
    let fixture_sql = ::sqlx::AssertSqlSafe(format!("SELECT id FROM {}", fixture_table));
    ::sqlx::query(fixture_sql).execute(db).await?;
    Ok(())
}

async fn environment_expect(db: &::sqlx::PgPool) -> Result<(), ::sqlx::Error> {
    let fixture_schema = ::std::env::var("FIXTURE_SCHEMA").expect("FIXTURE_SCHEMA is set");
    let fixture_sql = format!("SELECT id FROM {}", fixture_schema);
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

fn fixture_opaque_sql() -> String {
    vec!["SELECT", "1"].join(" ")
}

async fn opaque_assignment_in_if(db: &::sqlx::PgPool, fixture_table: &str, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = format!("SELECT id FROM {}", fixture_table);
    if fixture_flag {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_assignment_in_else(db: &::sqlx::PgPool, fixture_table: &str, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = String::new();
    if fixture_flag {
        fixture_sql = format!("SELECT id FROM {}", fixture_table);
    } else {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_match_arm(db: &::sqlx::PgPool, fixture_table: &str, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let fixture_sql = match fixture_flag {
        true => format!("SELECT id FROM {}", fixture_table),
        false => fixture_opaque_sql(),
    };
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}

async fn opaque_assignment_in_loop(db: &::sqlx::PgPool, fixture_table: &str, fixture_flag: bool) -> Result<(), ::sqlx::Error> {
    let mut fixture_sql = format!("SELECT id FROM {}", fixture_table);
    while fixture_flag {
        fixture_sql = fixture_opaque_sql();
    }
    ::sqlx::query(&fixture_sql).execute(db).await?;
    Ok(())
}
