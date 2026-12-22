use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn only(source: &str) -> crate::RustSqlExecution {
    let found = executions(source);
    assert_eq!(found.len(), 1, "{found:#?}");
    found.into_iter().next().unwrap()
}

#[test]
fn push_str_appends_a_literal_to_tracked_text() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            sql.push_str(" OFFSET 100");
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT id FROM accounts OFFSET 100");
    assert!(execution.identifier_origins.is_empty(), "{execution:#?}");
}

#[test]
fn push_str_appends_a_parameter_with_its_origin() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            sql.push_str(table);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT id FROM sql_placeholder_1");
    assert_eq!(execution.identifier_origins.len(), 1, "{execution:#?}");
    assert_eq!(execution.identifier_origins[0].target, "table");
}

#[test]
fn push_str_inside_one_branch_keeps_both_outcomes() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, choose: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            if choose {
                sql.push_str(" OFFSET 100");
            }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    let mut sqls = found
        .iter()
        .map(|execution| execution.sql_text.clone())
        .collect::<Vec<_>>();
    sqls.sort();
    assert_eq!(
        sqls,
        [
            "SELECT id FROM accounts",
            "SELECT id FROM accounts OFFSET 100"
        ],
        "{found:#?}"
    );
}

#[test]
fn push_str_a_parameter_inside_one_branch_stays_visible() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            if choose {
                sql.push_str(table);
            } else {
                sql.push_str(table);
            }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.identifier_origins.len(), 1, "{execution:#?}");
    assert_eq!(execution.identifier_origins[0].target, "table");
}

#[test]
fn other_string_mutations_make_tracked_text_opaque() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            sql.truncate(5);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn mutable_borrows_make_tracked_text_opaque() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, out: &mut String) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            std::mem::swap(&mut sql, out);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(found.is_empty(), "{found:#?}");
}
