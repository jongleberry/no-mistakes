use super::super::calls;
use crate::EmbeddedSqlKind;

fn only(source: &str) -> crate::EmbeddedSqlCall {
    let parsed = calls(source).unwrap();
    assert_eq!(parsed.len(), 1, "{parsed:#?}");
    parsed.into_iter().next().unwrap()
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
