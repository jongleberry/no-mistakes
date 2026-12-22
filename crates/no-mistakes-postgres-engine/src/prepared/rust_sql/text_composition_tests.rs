use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

#[test]
fn helper_composition_keeps_every_callers_own_origins() {
    let found = executions(
        r#"
        fn load<'q>(sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query(sql)
        }
        async fn run(db: &sqlx::PgPool, outer: &str) -> Result<(), sqlx::Error> {
            let outer_sql = format!("SELECT * FROM {}", outer);
            load(outer_sql.as_str()).execute(db).await?;
            load("SELECT * FROM fixture_table").execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(found[0].identifier_origins[0].target, "outer");
    assert!(found[1].identifier_origins.is_empty(), "{found:#?}");
}

#[test]
fn helper_parameter_positions_include_non_ident_patterns() {
    let found = executions(
        r#"
        fn load<'q>((_first,): (&str,), sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query(sql)
        }
        async fn run(db: &sqlx::PgPool, outer: &str, first: &str) -> Result<(), sqlx::Error> {
            let outer_sql = format!("SELECT * FROM {}", outer);
            load((first,), outer_sql.as_str()).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].identifier_origins[0].target, "outer");
}

#[test]
fn branch_text_merge_preserves_an_unbounded_hole() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, other: &str, choose: bool) -> Result<(), sqlx::Error> {
            let sql;
            if choose {
                sql = format!("SELECT * FROM {}", table);
            } else {
                sql = format!("SELECT * FROM {}", other);
            }
            sqlx::query(sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    // Each branch keeps its own alternative and both are checked.
    assert_eq!(found.len(), 2, "{found:#?}");
    let mut targets = found
        .iter()
        .map(|execution| execution.identifier_origins[0].target.clone())
        .collect::<Vec<_>>();
    targets.sort();
    assert_eq!(targets, ["other", "table"]);
    assert!(
        found.iter()
            .all(|execution| execution.sql_text == "SELECT * FROM sql_placeholder_1"),
        "{found:#?}"
    );
}

#[test]
fn branch_text_merge_keeps_each_mismatched_shape_as_its_own_alternative() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let sql;
            if choose {
                sql = format!("SELECT * FROM {}", table);
            } else {
                sql = "SELECT * FROM fixture_table".to_owned();
            }
            sqlx::query(sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    // The unbounded branch is still checked; the literal branch is clean.
    assert_eq!(found.len(), 2, "{found:#?}");
    let unbounded = found
        .iter()
        .find(|execution| !execution.identifier_origins.is_empty())
        .expect("the format! branch keeps its origin");
    assert_eq!(unbounded.identifier_origins[0].target, "table");
    assert!(
        found.iter().any(|execution| execution.sql_text
            == "SELECT * FROM fixture_table"
            && execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn branch_helper_queries_keep_each_branchs_own_text() {
    let found = executions(
        r#"
        fn load<'q>(sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query(sql)
        }
        async fn run(db: &sqlx::PgPool, outer: &str, other: &str, choose: bool) -> Result<(), sqlx::Error> {
            let outer_sql = format!("SELECT * FROM {}", outer);
            let query;
            if choose {
                query = load(outer_sql.as_str());
            } else {
                query = load("SELECT * FROM fixture_table");
            }
            query.execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(found[0].identifier_origins[0].target, "outer");
    assert!(
        found
            .iter()
            .any(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn copied_text_and_peeled_expressions_keep_their_provenance() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, fallible: Result<String, sqlx::Error>) -> Result<(), sqlx::Error> {
            let original = format!("SELECT * FROM {}", table);
            let copy = original;
            sqlx::query(copy).execute(db).await?;
            sqlx::query((format!("SELECT count(*) FROM {}", table))).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM {}", table)).execute(db).await?;
            sqlx::query(fallible?).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found
        .iter()
        .all(|execution| execution.identifier_origins[0].target == "table"));
}

#[test]
fn environment_origins_include_static_and_dynamic_keys() {
    let helper = executions(
        r#"
        fn load<'q>(sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query(sql)
        }
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let schema_sql = format!("SELECT * FROM {}", std::env::var("FIXTURE_SCHEMA").unwrap());
            load(schema_sql.as_str()).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        helper[0].identifier_origins[0].target,
        "std::env::var(\"FIXTURE_SCHEMA\")"
    );
    let dynamic = executions(
        r#"
        async fn run(db: &sqlx::PgPool, key: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {}", std::env::var(key).unwrap())).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        dynamic[0].identifier_origins[0].target,
        "std::env::var(<dynamic>)"
    );
}

#[test]
fn a_match_over_literals_validates_the_rebound_parameter() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let table = match table {
                "fixture_items" => "fixture_items",
                "fixture_orders" => "fixture_orders",
                _ => panic!("unknown table"),
            };
            sqlx::query(format!("SELECT id FROM {}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].identifier_origins.is_empty(), "{found:#?}");
}

#[test]
fn a_plain_reassignment_takes_its_new_value() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut table = table;
            table = "fixture_items";
            sqlx::query(format!("SELECT id FROM {}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].identifier_origins.is_empty(), "{found:#?}");
}
