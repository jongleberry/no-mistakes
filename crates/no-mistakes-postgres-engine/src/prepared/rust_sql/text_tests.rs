use super::calls;

fn only(source: &str) -> crate::EmbeddedSqlCall {
    let parsed = calls(source).unwrap();
    assert_eq!(parsed.len(), 1, "{parsed:#?}");
    parsed.into_iter().next().unwrap()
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
    let opaque = only(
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
fn query_builder_separates_pushed_fragments_from_push_bind_values() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, id: i64) -> Result<(), sqlx::Error> {
            let mut builder = ::sqlx::QueryBuilder::new("SELECT * FROM ");
            builder.push(table);
            builder.push(" WHERE id = ");
            builder.push_bind(id);
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM sql_placeholder_1 WHERE id = $1")
    );
    assert_eq!(call.identifier_origins.len(), 1);
    assert_eq!(call.identifier_origins[0].target, "table");
    assert_eq!(call.bound_parameters.len(), 1);
}

#[test]
fn query_builder_push_bind_of_a_name_is_not_an_identifier_origin() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT * FROM users WHERE id = ");
            builder.push_bind(table);
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM users WHERE id = $1")
    );
    assert!(call.identifier_origins.is_empty());
}

#[test]
fn helper_composition_instantiates_the_callers_origin() {
    let parsed = calls(
        r#"
        fn load(table: &str) -> impl Sized {
            sqlx::query(format!("SELECT * FROM {}", table))
        }
        async fn run(db: &sqlx::PgPool, outer: &str) -> Result<(), sqlx::Error> {
            load(outer).execute(db).await?; load("fixture_table").execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].identifier_origins[0].target, "outer");
}

#[test]
fn query_builder_chained_push_calls_compose_in_order() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, id: i64) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT * FROM ");
            builder.push(table).push(" WHERE id = ").push_bind(id);
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM sql_placeholder_1 WHERE id = $1")
    );
    assert_eq!(call.identifier_origins.len(), 1);
    assert_eq!(call.bound_parameters.len(), 1);
}

#[test]
fn helper_parameter_positions_include_non_ident_patterns() {
    let parsed = calls(
        r#"
        fn load((_first,): (&str,), table: &str) -> impl Sized {
            sqlx::query(format!("SELECT * FROM {}", table))
        }
        async fn run(db: &sqlx::PgPool, outer: &str, first: &str) -> Result<(), sqlx::Error> {
            load((first,), outer).execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].identifier_origins[0].target, "outer");
}
