use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

fn targets(found: &[crate::RustSqlExecution]) -> Vec<String> {
    let mut out = found
        .iter()
        .flat_map(|execution| {
            execution
                .identifier_origins
                .iter()
                .map(|origin| origin.target.clone())
        })
        .collect::<Vec<_>>();
    out.sort();
    out.dedup();
    out
}

fn wrap(body: &str) -> String {
    format!(
        r#"
        async fn run(db: &sqlx::PgPool, user_table: &str, flag: bool) -> Result<(), sqlx::Error> {{
            {body}
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }}
        "#
    )
}

// Every way a parameter can reach a local keeps its origin: a direct copy, a
// plain assignment, each copy method, String::from and a helper prelude all
// compose the same parameter hole as a direct read.

#[test]
fn a_match_over_differing_literals_keeps_each_alternative() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str, flag: bool) -> Result<(), sqlx::Error> {
            let prefix = match flag {
                true => "SELECT * FROM ",
                false => "SELECT id FROM ",
            };
            let sql = prefix.to_owned() + user_table;
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#;
    assert_eq!(targets(&executions(source)), ["user_table"]);
}

// Above the alternative limit a bounded literal match collapses to one hole
// rather than multiplying alternatives.
#[test]
fn a_wide_literal_match_falls_back_to_the_single_hole() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str, pick: u8) -> Result<(), sqlx::Error> {
            let prefix = match pick {
                0 => "SELECT a FROM ",
                1 => "SELECT b FROM ",
                2 => "SELECT c FROM ",
                3 => "SELECT d FROM ",
                4 => "SELECT e FROM ",
                5 => "SELECT f FROM ",
                6 => "SELECT g FROM ",
                7 => "SELECT h FROM ",
                8 => "SELECT i FROM ",
                _ => "SELECT j FROM ",
            };
            let sql = prefix.to_owned() + user_table;
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#;
    let found = executions(source);
    assert!(
        found
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}

// A helper's prelude statements compose parameter copies into the returned
// query text.
#[test]
fn a_helper_prelude_copy_keeps_the_origin() {
    let source = r#"
        async fn build(user_table: &str) -> sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments> {
            let table = user_table.to_string();
            let sql = format!("SELECT * FROM {table}");
            sqlx::query(&sql)
        }
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            build(user_table).execute(db).await?;
            Ok(())
        }
        "#;
    assert_eq!(targets(&executions(source)), ["user_table"]);
}

// String::from with a literal then a parameter push_str composes end to end.
#[test]
fn string_from_a_literal_then_push_str_composes() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            let mut sql = String::from("SELECT * FROM ");
            sql.push_str(user_table);
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#;
    assert_eq!(targets(&executions(source)), ["user_table"]);
}

// A non-ASCII capture name resolves the parameter behind it.
#[test]
fn a_non_ascii_capture_name_resolves() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            let 表 = user_table;
            sqlx::query(&format!("SELECT * FROM {表}")).execute(db).await?;
            Ok(())
        }
        "#;
    assert_eq!(targets(&executions(source)), ["user_table"]);
}
