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

// A match arm whose body is a bare expression still evaluates as a statement:
// the assignment reaches the join, so the parameter is not lost.
#[test]
fn a_helper_match_arm_without_braces_evaluates_its_expression() {
    let found = executions(
        r#"
        fn build<'q>(sql_in: &'q str, flag: bool) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
            let mut table = "items";
            match flag {
                true => table = sql_in,
                false => {}
            }
            let sql = format!("SELECT id FROM {table}");
            sqlx::query(sql.leak())
        }
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            build(user_table, true).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["user_table"], "{found:#?}");
}

// A `let` inside a branch shadows only within the branch: the outer binding
// is untouched, so the query that only ever uses the literal stays clean.
#[test]
fn a_let_inside_a_helper_branch_does_not_leak() {
    for (name, branch) in [
        ("if", r#"if flag { let table = sql_in; sink(table); }"#),
        (
            "if else",
            r#"if flag { sink("x"); } else { let table = sql_in; sink(table); }"#,
        ),
        (
            "match arm",
            r#"match flag { true => { let table = sql_in; sink(table); } false => {} }"#,
        ),
        (
            "while",
            r#"while flag { let table = sql_in; sink(table); break; }"#,
        ),
        (
            "loop",
            r#"loop { let table = sql_in; sink(table); break; }"#,
        ),
        (
            "for",
            r#"for item in [1] { let table = sql_in; sink(table); }"#,
        ),
    ] {
        let source = format!(
            r#"
            fn build<'q>(sql_in: &'q str, flag: bool) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                let table = "items";
                {branch}
                let sql = format!("SELECT id FROM {{table}}");
                sqlx::query(sql.leak())
            }}
            fn sink(text: &str) {{}}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table, true).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let found = executions(&source);
        assert!(
            found
                .iter()
                .all(|execution| execution.identifier_origins.is_empty()),
            "{name}: {found:#?}"
        );
    }
}

// The assignment to an outer name still survives the child scope: only the
// `let` bindings are dropped, never the writes through them.
#[test]
fn an_assignment_inside_a_helper_branch_still_survives() {
    for (name, branch) in [
        ("if", r#"if flag { table = sql_in; }"#),
        ("while", r#"while flag { table = sql_in; break; }"#),
        (
            "match arm",
            r#"match flag { true => { table = sql_in; } false => {} }"#,
        ),
    ] {
        let source = format!(
            r#"
            fn build<'q>(sql_in: &'q str, flag: bool) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                let mut table = "items";
                {branch}
                let sql = format!("SELECT id FROM {{table}}");
                sqlx::query(sql.leak())
            }}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table, true).execute(db).await?;
                Ok(())
            }}
            "#
        );
        assert_eq!(targets(&executions(&source)), ["user_table"], "{name}");
    }
}

// A helper that keeps its query in a local still resolves: the local's text
// and callee come from the prelude, so the parameter origin survives.
#[test]
fn a_helper_query_kept_in_a_local_is_not_skipped() {
    for (name, tail) in [("plain", "query"), ("bind", "query.bind(1)")] {
        let source = format!(
            r#"
            fn build<'q>(sql_in: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                let sql = format!("SELECT id FROM {{sql_in}}");
                let query = sqlx::query(sql.leak());
                {tail}
            }}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let found = executions(&source);
        assert_eq!(targets(&found), ["user_table"], "{name}: {found:#?}");
    }
}
