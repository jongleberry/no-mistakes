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
