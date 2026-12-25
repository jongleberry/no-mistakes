use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn origins(source: &str) -> Vec<String> {
    executions(source)
        .iter()
        .flat_map(|execution| {
            execution
                .identifier_origins
                .iter()
                .map(|origin| origin.target.clone())
        })
        .collect()
}

// Once the shadowing scope ends the outer name is the raw parameter again.
#[test]
fn the_raw_parameter_is_still_reported_after_the_scope() {
    for (name, construct) in [
        (
            "let else",
            r#"let Some(table) = Some(table) else { return Ok(()) };"#,
        ),
        ("destructuring let", r#"let (table, _) = (table, 1);"#),
    ] {
        let source = format!(
            r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {{
            {{
                {construct}
            }}
            let sql = format!("SELECT id FROM {{table}}");
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }}
        "#
        );
        // Inside a bare block the shadow drops with the block frame, so the use
        // after it is the raw parameter again.
        let found = origins(&source);
        assert!(
            found.iter().any(|target| target == "table"),
            "{name}: {found:?}"
        );
    }
}

// The initializer reads the parameter before the new binding exists.
#[test]
fn the_initializer_reads_the_outer_parameter() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {table}");
            sqlx::query(&sql).execute(db).await?;
            let (table, _) = (table, 1);
            Ok(())
        }
        "#;
    let found = origins(source);
    assert!(found.iter().any(|target| target == "table"), "{found:?}");
}

// Helper preludes scope pattern bindings exactly like function bodies.
#[test]
fn a_helper_prelude_pattern_shadows_the_parameter() {
    for (name, prelude) in [
        (
            "let else",
            r#"let Some(table) = Some(sql_in) else { panic!() };"#,
        ),
        (
            "match arm",
            r#"match Some(sql_in) { Some(table) => { let sql = format!("SELECT id FROM {table}"); return sqlx::query(sql.leak()); } None => {} }"#,
        ),
        (
            "if let",
            r#"if let Some(table) = Some(sql_in) { let sql = format!("SELECT id FROM {table}"); return sqlx::query(sql.leak()); }"#,
        ),
    ] {
        let source = format!(
            r#"
            fn build<'q>(sql_in: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                {prelude}
                sqlx::query("SELECT 1")
            }}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table).execute(db).await?;
                Ok(())
            }}
            "#
        );
        assert!(
            origins(&source).is_empty(),
            "{name}: {:?}",
            origins(&source)
        );
    }
}

// `if let ... && ...` chains bind every pattern in the chain for the branch.
#[test]
fn a_let_chain_shadows_every_pattern() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            if let Some(table) = Some(table) && table.len() > 0 {
                let sql = format!("SELECT id FROM {table}");
                sqlx::query(&sql).execute(db).await?;
            }
            Ok(())
        }
        "#;
    let parsed = syn::parse_file(source);
    if let Ok(file) = parsed {
        let found = parsed_file(&file).unwrap().executions;
        let targets: Vec<String> = found
            .iter()
            .flat_map(|execution| {
                execution
                    .identifier_origins
                    .iter()
                    .map(|origin| origin.target.clone())
            })
            .collect();
        assert!(targets.is_empty(), "let chain: {targets:?}");
    }
}
