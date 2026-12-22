use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

#[test]
fn direct_calls_record_the_resolved_sqlx_function() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(&format!("SELECT id FROM {}", table)).execute(db).await?;
            sqlx::query_as::<_, (i64,)>(&format!("SELECT id FROM {}", table)).execute(db).await?;
            sqlx::query_scalar::<_, i64>(&format!("SELECT id FROM {}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    let callees: Vec<_> = found
        .iter()
        .map(|execution| execution.callee.as_deref())
        .collect();
    assert_eq!(
        callees,
        vec![Some("query"), Some("query_as"), Some("query_scalar")],
        "{found:#?}"
    );
}

#[test]
fn inline_macros_record_the_resolved_sqlx_function() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            sqlx::query!("SELECT id FROM fixture_items").execute(db).await?;
            sqlx::query_as!(Row, "SELECT id FROM fixture_items").execute(db).await?;
            Ok(())
        }
        "#,
    );
    let callees: Vec<_> = found
        .iter()
        .map(|execution| execution.callee.as_deref())
        .collect();
    assert_eq!(callees, vec![Some("query"), Some("query_as")], "{found:#?}");
}

#[test]
fn helper_executions_record_the_helpers_own_function() {
    let found = executions(
        r#"
        fn load<'q>(sql: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            sqlx::query_scalar(sql)
        }
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {}", table);
            load(sql.as_str()).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(
        found[0].callee.as_deref(),
        Some("query_scalar"),
        "{found:#?}"
    );
}

#[test]
fn query_builder_executions_have_no_function_name() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT id FROM ");
            builder.push(table);
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].callee, None, "{found:#?}");
}
