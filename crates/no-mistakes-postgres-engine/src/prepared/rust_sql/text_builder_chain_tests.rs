use super::parsed_file;

fn rendered(body: &str) -> Vec<String> {
    let source = format!(
        "async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {{ {body} Ok(()) }}"
    );
    parsed_file(&syn::parse_file(&source).unwrap())
        .unwrap()
        .executions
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
        assert_eq!(
            rendered(body),
            ["SELECT id FROM sql_placeholder_1"],
            "{body}"
        );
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
    ] {
        assert!(rendered(&format!("{NAMED} {body}")).is_empty(), "{body}");
    }
}

#[test]
fn typed_finishers_record_like_build() {
    for finisher in [
        "build_query_as",
        "build_query_as::<Row>",
        "build_query_scalar",
        "build_query_scalar::<i64>",
    ] {
        for body in [
            format!("builder.push(table).{finisher}().fetch_one(db).await?;"),
            format!("builder.push(table); let query = builder.{finisher}(); query.fetch_all(db).await?;"),
        ] {
            assert_eq!(
                rendered(&format!("{NAMED} {body}")),
                ["SELECT id FROM sql_placeholder_1"],
                "{body}"
            );
        }
    }
}
