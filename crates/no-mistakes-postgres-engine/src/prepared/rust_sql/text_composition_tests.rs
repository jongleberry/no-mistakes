use super::super::calls;

fn only(source: &str) -> crate::EmbeddedSqlCall {
    let parsed = calls(source).unwrap();
    assert_eq!(parsed.len(), 1, "{parsed:#?}");
    parsed.into_iter().next().unwrap()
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
