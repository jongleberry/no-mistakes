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
        found
            .iter()
            .any(|execution| !execution.identifier_origins.is_empty()),
        "the kept alternatives are still checked: {found:#?}"
    );
}

#[test]
fn many_optional_filters_without_an_unbounded_origin_stay_complete() {
    let found = executions(
        r#"
        async fn built(db: &sqlx::PgPool, a: Option<i64>, b: Option<&str>, c: Option<&str>, d: Option<i64>) -> Result<(), sqlx::Error> {
            let mut query = sqlx::QueryBuilder::new("SELECT id FROM items WHERE true");
            if let Some(a) = a { query.push(" AND a = ").push_bind(a); }
            if let Some(b) = b { query.push(" AND b = ").push_bind(b); }
            if let Some(c) = c { query.push(" AND c = ").push_bind(c); }
            if let Some(d) = d { query.push(" AND d = ").push_bind(d); }
            query.build().fetch_all(db).await?;
            Ok(())
        }
        async fn pushed(db: &sqlx::PgPool, a: bool, b: bool, c: bool, d: bool, limit: i64) -> Result<(), sqlx::Error> {
            let mut sql = String::from("SELECT id FROM items WHERE true");
            if a { sql.push_str(" AND a = 1"); }
            if b { sql.push_str(" AND b = 2"); }
            if c { sql.push_str(" AND c = 3"); }
            if d { sql.push_str(" AND d = 4"); }
            sql.push_str(&format!(" LIMIT {limit}"));
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    let lines: std::collections::BTreeSet<_> = found.iter().map(|e| e.line).collect();
    assert_eq!(lines.len(), 2, "both executions are recorded: {found:#?}");
    assert!(
        found.iter().all(|execution| execution.incomplete.is_none()),
        "nothing unbounded was dropped: {found:#?}"
    );
}

#[test]
fn an_unbounded_origin_in_a_dropped_alternative_is_incomplete() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, column: &str, a: bool, b: bool, c: bool, d: bool) -> Result<(), sqlx::Error> {
            let mut query = sqlx::QueryBuilder::new("SELECT id FROM items WHERE true");
            if a { query.push(" AND a = 1"); }
            if b { query.push(" AND b = 2"); }
            if c { query.push(" AND c = 3"); }
            if d { query.push(" AND d = 4"); } else { query.push(" ORDER BY ").push(column); }
            query.build().fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(
        targets(&found).is_empty(),
        "only dropped text has it: {found:#?}"
    );
    assert!(
        found.iter().any(|execution| execution.incomplete.is_some()),
        "a dropped unbounded origin is never silent: {found:#?}"
    );
}

#[test]
fn a_precision_argument_is_not_read_as_the_formatted_value() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, width: usize, table: &str, column: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT {2} FROM {:.*}", width, table, column);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["column", "table"], "{found:#?}");
}
