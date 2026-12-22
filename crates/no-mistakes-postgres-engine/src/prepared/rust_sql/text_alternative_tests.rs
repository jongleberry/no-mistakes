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
