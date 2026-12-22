use super::parsed_file;

pub(crate) struct Seen {
    pub sql_text: Option<String>,
    pub identifier_origins: Vec<crate::EmbeddedSqlIdentifierOrigin>,
}

pub(crate) fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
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
fn direct_format_tracks_a_parameter_identifier() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM sql_placeholder_1")
    );
    assert_eq!(call.identifier_origins.len(), 1);
    assert_eq!(call.identifier_origins[0].placeholder, 1);
    assert_eq!(call.identifier_origins[0].target, "table");
}

#[test]
fn explicit_format_arguments_override_implicit_capture_names() {
    let explicit = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let fixture_table = "fixture_table";
            sqlx::query(format!("SELECT * FROM {table}", table = fixture_table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        explicit.sql_text.as_deref(),
        Some("SELECT * FROM fixture_table")
    );
    assert!(explicit.identifier_origins.is_empty());
    let implicit = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {table}")).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(implicit.identifier_origins[0].target, "table");
}

#[test]
fn concatenation_tracks_environment_through_a_local() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let schema = std::env::var("SCHEMA").unwrap();
            let sql = "SELECT * FROM ".to_owned() + schema.as_str() + ".users";
            sqlx::query(sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM sql_placeholder_1.users")
    );
    assert_eq!(
        call.identifier_origins[0].target,
        "std::env::var(\"SCHEMA\")"
    );
}

#[test]
fn opaque_strings_and_bind_values_have_no_identifier_origin() {
    let opaque = none(
        r#"
        async fn run(db: &sqlx::PgPool, sql: &str, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(sql).bind(table).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(opaque.sql_text.is_none());
    assert!(opaque.identifier_origins.is_empty());
    let bound = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query("SELECT * FROM users WHERE id = $1").bind(table).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        bound.sql_text.as_deref(),
        Some("SELECT * FROM users WHERE id = $1")
    );
    assert!(bound.identifier_origins.is_empty());
}
#[test]
fn format_edges_track_numeric_arguments_escaped_braces_and_opaque_specs() {
    let numeric = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {0}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(numeric.identifier_origins[0].target, "table");
    let escaped = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT {{{}}}", table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        escaped.sql_text.as_deref(),
        Some("SELECT {sql_placeholder_1}")
    );
    assert_eq!(escaped.identifier_origins[0].target, "table");
    for (format, marker) in [
        (r#"format!("SELECT {", table)"#, "unclosed"),
        (r#"format!("SELECT {table-name}")"#, "invalid spec"),
    ] {
        let source = format!(
            r#"
            async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {{
                sqlx::query({format}).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let call = only(&source);
        assert_eq!(
            call.sql_text.as_deref(),
            Some("SELECT sql_placeholder_1"),
            "{marker}"
        );
        assert!(call.identifier_origins.is_empty(), "{marker}");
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
