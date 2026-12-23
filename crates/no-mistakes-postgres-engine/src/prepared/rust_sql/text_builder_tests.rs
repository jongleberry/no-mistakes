use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn only(source: &str) -> crate::RustSqlExecution {
    let found = executions(source);
    assert_eq!(found.len(), 1, "{found:#?}");
    found.into_iter().next().unwrap()
}

#[test]
fn query_builder_separates_pushed_fragments_from_push_bind_values() {
    let execution = only(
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
        execution.sql_text,
        "SELECT * FROM sql_placeholder_1 WHERE id = $1"
    );
    assert_eq!(execution.identifier_origins.len(), 1);
    assert_eq!(execution.identifier_origins[0].target, "table");
}

#[test]
fn query_builder_push_bind_of_a_name_is_not_an_identifier_origin() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT * FROM users WHERE id = ");
            builder.push_bind(table);
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT * FROM users WHERE id = $1");
    assert!(execution.identifier_origins.is_empty());
}

#[test]
fn query_builder_chained_push_calls_compose_in_order() {
    let execution = only(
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
        execution.sql_text,
        "SELECT * FROM sql_placeholder_1 WHERE id = $1"
    );
    assert_eq!(execution.identifier_origins.len(), 1);
}

#[test]
fn literal_query_builder_renders_its_text() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut builder = sqlx::QueryBuilder::new("SELECT 1");
            builder.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT 1");
    assert!(!execution.dynamic);
}

#[test]
fn a_builder_changed_on_only_one_branch_is_not_proven() {
    let found = executions(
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
    );
    // Both builder states reach the execution as alternatives: neither is
    // dropped, so a violation in either would be checked.
    assert_eq!(found.len(), 2, "{found:#?}");
    let mut sqls = found
        .iter()
        .map(|execution| execution.sql_text.clone())
        .collect::<Vec<_>>();
    sqls.sort();
    assert_eq!(
        sqls,
        [
            "SELECT * FROM fixture_table",
            "SELECT * FROM fixture_table WHERE id = 1"
        ]
    );
}

#[test]
fn two_builder_executions_each_keep_their_own_text() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut first = sqlx::QueryBuilder::new("SELECT id FROM ");
            first.push(table);
            first.build().execute(db).await?;
            let mut second = sqlx::QueryBuilder::new("SELECT id FROM fixture_items");
            second.build().execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!(found[0].identifier_origins.len(), 1);
    assert!(found[1].identifier_origins.is_empty());
}

#[test]
fn builder_never_creates_a_shared_call_record() {
    let parsed = parsed_file(
        &syn::parse_file(
            r#"
            async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
                let mut builder = sqlx::QueryBuilder::new("SELECT id FROM ");
                builder.push(table);
                builder.build().execute(db).await?;
                Ok(())
            }
            "#,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(parsed.calls.is_empty(), "{:#?}", parsed.calls);
    assert_eq!(parsed.executions.len(), 1);
}

#[test]
fn ordinary_new_expressions_and_non_builder_pushes_are_ignored() {
    let parsed = parsed_file(
        &syn::parse_file(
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
        .unwrap(),
    )
    .unwrap();
    assert_eq!(parsed.calls.len(), 1);
    assert_eq!(parsed.calls[0].sql_text.as_deref(), Some("SELECT 1"));
}

fn rendered(body: &str) -> Vec<String> {
    executions(&format!(
        "async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {{ {body} Ok(()) }}"
    ))
    .into_iter()
    .map(|execution| execution.sql_text)
    .collect()
}

const NAMED: &str = "let mut builder = sqlx::QueryBuilder::new(\"SELECT id FROM \");";

#[test]
fn chained_pushes_on_a_named_builder_are_applied_exactly_once() {
    for body in [
        "builder.push(table).build().execute(db).await?;",
        "(builder.push(table)).build().execute(db).await?;",
        "let query = builder.push(table).build(); query.execute(db).await?;",
        "let query; query = builder.push(table).build(); query.execute(db).await?;",
        "builder.push(table).build().persistent(false).execute(db).await?;",
    ] {
        assert_eq!(
            rendered(&format!("{NAMED} {body}")),
            ["SELECT id FROM sql_placeholder_1"],
            "{body}"
        );
    }
}

#[test]
fn a_chain_leaves_its_pushes_on_the_builder_for_the_next_execution() {
    let body = format!(
        "{NAMED} builder.push(\"a\").build().execute(db).await?; \
         builder.push(\", b\").build().execute(db).await?;"
    );
    assert_eq!(rendered(&body), ["SELECT id FROM a", "SELECT id FROM a, b"]);
}

#[test]
fn temporary_builders_execute_their_constructor_and_chain() {
    for body in [
        "sqlx::QueryBuilder::new(\"SELECT id FROM \").push(table).build().execute(db).await?;",
        "(sqlx::QueryBuilder::new(\"SELECT id FROM \")).push(table).build().fetch_one(db).await?;",
    ] {
        assert_eq!(rendered(body), ["SELECT id FROM sql_placeholder_1"], "{body}");
    }
    assert_eq!(
        rendered("sqlx::QueryBuilder::new(\"SELECT 1\").build().execute(db).await?;"),
        ["SELECT 1"]
    );
}

#[test]
fn unrecognized_builder_chains_record_no_execution() {
    for body in [
        "builder.reset().push(table).build().execute(db).await?;",
        "(&mut builder).push(table).build().execute(db).await?;",
        "builder.push(table).separated(\", \").build().execute(db).await?;",
        "self.builder.push(table).build().execute(db).await?;",
        "builder.push(table).build_query_as::<Row>().fetch_all(db).await?;",
    ] {
        assert!(rendered(&format!("{NAMED} {body}")).is_empty(), "{body}");
    }
}
