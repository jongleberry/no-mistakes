use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

#[test]
fn integer_and_bool_parameters_are_not_identifier_origins() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, year: u32, flag: bool, count: i64, size: usize) -> Result<(), sqlx::Error> {
            sqlx::query(&format!("SELECT id FROM events_{}", year)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM flags_{}", flag)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM counts_{}", count)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM sizes_{}", size)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 4, "{found:#?}");
    assert!(
        found
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn references_and_option_wrappers_keep_integer_bounds() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, year: &u32, maybe: Option<u32>) -> Result<(), sqlx::Error> {
            sqlx::query(&format!("SELECT id FROM events_{}", year)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM events_{}", maybe)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        found
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn textual_and_unreadable_parameters_stay_identifier_origins() {
    let found = executions(
        r#"
        async fn run<Sort>(db: &sqlx::PgPool, table: &str, owned: String, sort: Sort) -> Result<(), sqlx::Error> {
            sqlx::query(&format!("SELECT id FROM {}", table)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM {}", owned)).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM {}", sort)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(
        found
            .iter()
            .all(|execution| !execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

#[test]
fn helper_parameters_substituted_with_integer_inputs_stay_quiet() {
    let found = executions(
        r#"
        fn load<'q>(sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query(sql)
        }
        async fn run(db: &sqlx::PgPool, year: u32) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM events_{}", year);
            load(sql.as_str()).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].identifier_origins.is_empty(), "{found:#?}");
}
