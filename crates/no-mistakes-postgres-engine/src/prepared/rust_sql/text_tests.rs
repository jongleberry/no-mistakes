use super::calls;
use crate::EmbeddedSqlKind;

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

#[test]
fn branch_text_merge_preserves_an_unbounded_hole() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, other: &str, choose: bool) -> Result<(), sqlx::Error> {
            let sql;
            if choose {
                sql = format!("SELECT * FROM {}", table);
            } else {
                sql = format!("SELECT * FROM {}", other);
            }
            sqlx::query(sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT * FROM sql_placeholder_1")
    );
    assert_eq!(call.identifier_origins[0].target, "table");
}

#[test]
fn branch_text_merge_makes_mismatched_shapes_opaque() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let sql;
            if choose {
                sql = format!("SELECT * FROM {}", table);
            } else {
                sql = "SELECT * FROM fixture_table".to_owned();
            }
            sqlx::query(sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(call.sql_text.is_none());
    assert!(call.identifier_origins.is_empty());
}

#[test]
fn branch_helper_queries_merge_their_instantiated_text() {
    let parsed = calls(
        r#"
        fn load(table: &str) -> impl Sized {
            sqlx::query(format!("SELECT * FROM {}", table))
        }
        async fn run(db: &sqlx::PgPool, outer: &str, other: &str, choose: bool) -> Result<(), sqlx::Error> {
            let query;
            if choose {
                query = load(outer);
            } else {
                query = load(other);
            }
            query.execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].identifier_origins[0].target, "outer");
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
    let variable_format = only(
        r#"
        async fn run(db: &sqlx::PgPool, template: &str, table: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!(template, table)).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(variable_format.sql_text.is_none());
    let unparsable = only(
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
fn copied_text_and_peeled_expressions_keep_their_provenance() {
    let parsed = calls(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, fallible: Result<String, sqlx::Error>) -> Result<(), sqlx::Error> {
            let original = format!("SELECT * FROM {}", table);
            let copy = original;
            sqlx::query(copy).execute(db).await?;
            sqlx::query((format!("SELECT count(*) FROM {}", table))).execute(db).await?;
            sqlx::query(&format!("SELECT id FROM {}", table)).execute(db).await?;
            sqlx::query(fallible?).execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(parsed.len(), 4);
    assert!(parsed[..3]
        .iter()
        .all(|call| call.identifier_origins[0].target == "table"));
    assert!(parsed[3].sql_text.is_none());
}

#[test]
fn copied_opaque_values_do_not_become_text() {
    let call = only(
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

#[test]
fn environment_origins_include_static_and_dynamic_keys() {
    let helper = calls(
        r#"
        fn load() -> impl Sized {
            sqlx::query(format!("SELECT * FROM {}", std::env::var("FIXTURE_SCHEMA").unwrap()))
        }
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            load().execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(
        helper[0].identifier_origins[0].target,
        "std::env::var(\"FIXTURE_SCHEMA\")"
    );
    let dynamic = only(
        r#"
        async fn run(db: &sqlx::PgPool, key: &str) -> Result<(), sqlx::Error> {
            sqlx::query(format!("SELECT * FROM {}", std::env::var(key).unwrap())).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(
        dynamic.identifier_origins[0].target,
        "std::env::var(<dynamic>)"
    );
}

#[test]
fn literal_query_builder_stays_inline() {
    let call = only(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT 1");
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(call.sql_text.as_deref(), Some("SELECT 1"));
    assert_eq!(call.kind, EmbeddedSqlKind::Inline);
}

#[test]
fn a_builder_changed_on_only_one_branch_is_not_proven() {
    let parsed = calls(
        r#"
        async fn run(db: &sqlx::PgPool, choose: bool) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT * FROM fixture_table");
            if choose {
                builder.push(" WHERE id = 1");
            }
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert!(parsed.is_empty());
}

#[test]
fn ordinary_new_expressions_and_non_builder_pushes_are_ignored() {
    let parsed = calls(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let text = std::string::String::new();
            let mut values = Vec::new();
            values.push("not sql");
            sqlx::query("SELECT 1").execute(db).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].sql_text.as_deref(), Some("SELECT 1"));
}
