use super::parsed_file;

struct Seen {
    sql_text: Option<String>,
    identifier_origins: Vec<crate::EmbeddedSqlIdentifierOrigin>,
}

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn only(source: &str) -> Seen {
    let found = executions(source);
    assert_eq!(found.len(), 1, "{found:#?}");
    let execution = found.into_iter().next().unwrap();
    Seen {
        sql_text: Some(execution.sql_text),
        identifier_origins: execution.identifier_origins,
    }
}

fn none(source: &str) -> Seen {
    let found = executions(source);
    assert!(found.is_empty(), "{found:#?}");
    Seen {
        sql_text: None,
        identifier_origins: Vec::new(),
    }
}

#[test]
fn opaque_format_inputs_do_not_manufacture_sql() {
    let variable_format = none(
        r#"
        async fn run(db: &sqlx::PgPool, template: &str, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!(template, table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(variable_format.sql_text.is_none());
    let unparsable = none(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            sqlx::query(format!(=>)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(unparsable.sql_text.is_none());
    let misplaced_named = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {}", fixture.table = table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(misplaced_named.identifier_origins.is_empty());
}

#[test]
fn copied_opaque_values_do_not_become_text() {
    let call = none(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let copied = table;
            sqlx::query(copied).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(call.sql_text.is_none());
    assert!(call.identifier_origins.is_empty());
}
