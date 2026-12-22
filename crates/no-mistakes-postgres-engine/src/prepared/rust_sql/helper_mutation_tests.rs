use super::parsed_file;

fn executions(source: &str) -> Vec<crate::RustSqlExecution> {
    parsed_file(&syn::parse_file(source).unwrap())
        .unwrap()
        .executions
}

// A mutation inside a branch writes through the child scope: the outer name
// must not still read as the literal afterwards.
#[test]
fn a_mutation_inside_a_helper_branch_is_not_forgotten() {
    for (name, branch) in [
        ("if", r#"if flag { table.push_str(sql_in); }"#),
        (
            "else",
            r#"if flag { sink("x"); } else { table.push_str(sql_in); }"#,
        ),
        (
            "match arm braces",
            r#"match flag { true => { table.push_str(sql_in); } false => {} }"#,
        ),
        (
            "match arm bare",
            r#"match flag { true => table.push_str(sql_in), false => {} }"#,
        ),
        ("while", r#"while flag { table.push_str(sql_in); break; }"#),
        ("loop", r#"loop { table.push_str(sql_in); break; }"#),
        ("for", r#"for item in [1] { table.push_str(sql_in); }"#),
        (
            "mutable borrow",
            r#"if flag { append(sql_in, &mut table); }"#,
        ),
    ] {
        let source = format!(
            r#"
            fn build<'q>(sql_in: &'q str, flag: bool) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                let mut table = String::from("items");
                {branch}
                let sql = format!("SELECT id FROM {{table}}");
                sqlx::query(sql.leak())
            }}
            fn sink(text: &str) {{}}
            fn append(text: &str, into: &mut String) {{}}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table, true).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let found = executions(&source);
        assert!(
            found.iter().any(|execution| {
                execution.dynamic
                    || !execution.identifier_origins.is_empty()
                    || execution.incomplete.is_some()
            }),
            "{name}: mutation forgotten, query reads as the literal: {found:#?}"
        );
    }
}

// New names a `let` pattern binds still shadow only inside the branch: the
// outer binding stays exactly what it was.
#[test]
fn a_let_pattern_inside_a_helper_branch_still_only_shadows() {
    let found = executions(
        r#"
        fn build<'q>(sql_in: &'q str, flag: bool) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            let table = "items";
            if flag {
                let (table, other) = (sql_in, sql_in);
                sink(table);
                sink(other);
            }
            let sql = format!("SELECT id FROM {table}");
            sqlx::query(sql.leak())
        }
        fn sink(text: &str) {}
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            build(user_table, true).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(
        found
            .iter()
            .all(|execution| execution.identifier_origins.is_empty()),
        "{found:#?}"
    );
}
