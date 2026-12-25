use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn targets(found: &[crate::RustSqlExecution]) -> Vec<String> {
    let mut out = found
        .iter()
        .flat_map(|execution| {
            execution
                .identifier_origins
                .iter()
                .map(|origin| origin.target.clone())
        })
        .collect::<Vec<_>>();
    out.sort();
    out
}

// A bounded branch never hides an unbounded one, in either branch order.
#[test]
fn a_dynamic_sort_direction_beside_a_dynamic_table_keeps_both_origins() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, direction: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {} ORDER BY id {}", table, direction);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["direction", "table"], "{found:#?}");
    let bounded = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {} ORDER BY id {}", "fixture_table", "ASC");
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(
        bounded
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{bounded:#?}"
    );
}

#[test]
fn assert_sql_safe_unwraps_directly_and_through_a_local() {
    let direct = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(sqlx::AssertSqlSafe(format!("SELECT id FROM {}", table)))
                .fetch_all(db)
                .await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&direct), ["table"], "{direct:#?}");
    let local = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = sqlx::AssertSqlSafe(format!("SELECT id FROM {}", table));
            sqlx::query(sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&local), ["table"], "{local:#?}");
    let imported = executions(
        r#"
        use sqlx::AssertSqlSafe;
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(AssertSqlSafe(format!("SELECT id FROM {}", table)))
                .fetch_all(db)
                .await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&imported), ["table"], "{imported:#?}");
}

#[test]
fn a_user_defined_assert_sql_safe_does_not_unwrap() {
    let found = executions(
        r#"
        fn AssertSqlSafe(input: String) -> String {
            input
        }
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(AssertSqlSafe(format!("SELECT id FROM {}", table)))
                .fetch_all(db)
                .await?;
            Ok(())
        }
        "#,
    );
    // The user's own function is not sqlx's transparent wrapper, so the text
    // does not compose and no origin is proven through it.
    assert!(
        found
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn expect_with_its_message_still_composes() {
    // `std::env::var("X").expect("…")` composes exactly like `.unwrap()` does.
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let schema = std::env::var("FIXTURE_SCHEMA").expect("FIXTURE_SCHEMA is set");
            let sql = format!("SELECT id FROM {}", schema);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        targets(&found),
        ["std::env::var(\"FIXTURE_SCHEMA\")"],
        "{found:#?}"
    );
    // The mechanic is type-blind peeling of the one-argument expect off any receiver.
    let local = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {}", table);
            sqlx::query(sql.expect("present").as_str()).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&local), ["table"], "{local:#?}");
}
