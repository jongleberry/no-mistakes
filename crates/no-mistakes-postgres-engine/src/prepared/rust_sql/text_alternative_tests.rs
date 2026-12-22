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
fn a_bounded_branch_never_hides_an_unbounded_one() {
    for choose_first in [true, false] {
        let (when_choose, when_else) = if choose_first {
            (
                r#"sql = format!("SELECT * FROM {}", table);"#,
                r#"sql = "SELECT * FROM fixture_table".to_owned();"#,
            )
        } else {
            (
                r#"sql = "SELECT * FROM fixture_table".to_owned();"#,
                r#"sql = format!("SELECT * FROM {}", table);"#,
            )
        };
        let source = format!(
            r#"
            async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {{
                let sql;
                if choose {{
                    {when_choose}
                }} else {{
                    {when_else}
                }}
                sqlx::query(sql).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let found = executions(&source);
        assert_eq!(targets(&found), ["table"], "choose_first={choose_first}");
    }
}

#[test]
fn an_if_else_with_different_text_checks_both_and_a_bounded_twin_is_clean() {
    let unbounded = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let sql = if choose {
                format!("SELECT * FROM {}", table)
            } else {
                format!("SELECT id FROM {} WHERE id = 1", table)
            };
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(unbounded.len(), 2, "{unbounded:#?}");
    assert!(
        unbounded
            .iter()
            .all(|execution| !execution.identifier_origins.is_empty()),
        "{unbounded:#?}"
    );
    let bounded = executions(
        r#"
        async fn run(db: &sqlx::PgPool, choose: bool) -> Result<(), sqlx::Error> {
            let sql = if choose {
                "SELECT * FROM fixture_table".to_owned()
            } else {
                "SELECT id FROM fixture_table WHERE id = 1".to_owned()
            };
            sqlx::query(&sql).execute(db).await?;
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
fn compound_assign_appends_like_push_str() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            sql += table;
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["table"], "{found:#?}");
    let bounded = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            sql += "fixture_table";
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
fn a_conditional_compound_assign_keeps_both_outcomes() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            if choose {
                sql += table;
            } else {
                sql += "fixture_table";
            }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["table"], "{found:#?}");
}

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
fn unparseable_text_with_an_unbounded_origin_records_an_incomplete_entry() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {} ORDER BY", table);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(targets(&found), ["table"]);
    assert!(
        found[0].incomplete.is_some(),
        "an unparseable composition with a proven origin is never silent: {found:#?}"
    );
}

#[test]
fn parseable_text_records_no_incomplete_entry() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {}", table);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].incomplete.is_none(), "{found:#?}");
}

#[test]
fn more_than_eight_alternatives_record_an_incomplete_entry() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, a: bool, b: bool, c: bool, d: bool) -> Result<(), sqlx::Error> {
            let mut sql = format!("SELECT id FROM {}", table);
            if a { sql.push_str(" WHERE a = 1"); }
            if b { sql.push_str(" AND b = 2"); }
            if c { sql.push_str(" AND c = 3"); }
            if d { sql.push_str(" AND d = 4"); }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(!found.is_empty(), "{found:#?}");
    assert!(
        found.iter().any(|execution| execution.incomplete.is_some()),
        "16 branch combinations overflow the alternative limit: {found:#?}"
    );
    assert!(
        found.iter().any(|execution| !execution.identifier_origins.is_empty()),
        "the kept alternatives are still checked: {found:#?}"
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
    // The analyzer is type-blind; the mechanic under test is that `expect`
    // peels with its one message argument exactly like `unwrap` does.
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {}", table);
            sqlx::query(sql.expect("present").as_str()).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["table"], "{found:#?}");
}
