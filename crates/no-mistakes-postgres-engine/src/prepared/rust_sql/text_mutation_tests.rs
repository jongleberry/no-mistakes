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

fn only(source: &str) -> crate::RustSqlExecution {
    let found = executions(source);
    assert_eq!(found.len(), 1, "{found:#?}");
    found.into_iter().next().unwrap()
}

#[test]
fn push_str_appends_a_literal_to_tracked_text() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            sql.push_str(" OFFSET 100");
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT id FROM accounts OFFSET 100");
    assert!(execution.identifier_origins.is_empty(), "{execution:#?}");
}

#[test]
fn push_str_appends_a_parameter_with_its_origin() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            sql.push_str(table);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.sql_text, "SELECT id FROM sql_placeholder_1");
    assert_eq!(execution.identifier_origins.len(), 1, "{execution:#?}");
    assert_eq!(execution.identifier_origins[0].target, "table");
}

#[test]
fn push_str_inside_one_branch_keeps_both_outcomes() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, choose: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            if choose {
                sql.push_str(" OFFSET 100");
            }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    let mut sqls = found
        .iter()
        .map(|execution| execution.sql_text.clone())
        .collect::<Vec<_>>();
    sqls.sort();
    assert_eq!(
        sqls,
        [
            "SELECT id FROM accounts",
            "SELECT id FROM accounts OFFSET 100"
        ],
        "{found:#?}"
    );
}

#[test]
fn push_str_a_parameter_inside_one_branch_stays_visible() {
    let execution = only(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, choose: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM ".to_string();
            if choose {
                sql.push_str(table);
            } else {
                sql.push_str(table);
            }
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(execution.identifier_origins.len(), 1, "{execution:#?}");
    assert_eq!(execution.identifier_origins[0].target, "table");
}

#[test]
fn other_string_mutations_make_tracked_text_opaque() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            sql.truncate(5);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn mutable_borrows_make_tracked_text_opaque() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, out: &mut String) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT id FROM accounts".to_string();
            std::mem::swap(&mut sql, out);
            sqlx::query(&sql).fetch_all(db).await?;
            Ok(())
        }
        "#,
    );
    assert!(found.is_empty(), "{found:#?}");
}

// SQL built up from an empty string constructor is checked: `String::new`,
// `String::with_capacity` and `String::default` all start as empty text, so
// `push_str` and `+=` appends compose the query instead of vanishing.
#[test]
fn an_empty_string_constructor_starts_empty_text() {
    for (name, init) in [
        ("new", "String::new()"),
        ("with_capacity", "String::with_capacity(64)"),
        ("default", "String::default()"),
    ] {
        let source = format!(
            r#"
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                let mut sql = {init};
                sql.push_str("SELECT id FROM ");
                sql.push_str(user_table);
                sqlx::query(&sql).execute(db).await?;
                Ok(())
            }}
            "#
        );
        let found = executions(&source);
        assert_eq!(targets(&found), ["user_table"], "{name}: {found:#?}");
    }
}

// The same composition through `+=` in a function body, and through a helper
// prelude, keeps the parameter origin.
#[test]
fn an_empty_string_constructor_compounds_in_bodies_and_helpers() {
    let found = executions(
        r#"
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            let mut sql = String::new();
            sql += "SELECT id FROM ";
            sql += user_table;
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&found), ["user_table"], "{found:#?}");

    for (name, append) in [
        (
            "push_str",
            r#"sql.push_str("SELECT id FROM "); sql.push_str(sql_in);"#,
        ),
        ("plus_assign", r#"sql += "SELECT id FROM "; sql += sql_in;"#),
    ] {
        let helper = executions(&format!(
            r#"
            fn build<'q>(sql_in: &'q str) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {{
                let mut sql = String::new();
                {append}
                sqlx::query(sql.leak())
            }}
            async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {{
                build(user_table).execute(db).await?;
                Ok(())
            }}
            "#
        ));
        assert_eq!(targets(&helper), ["user_table"], "{name}: {helper:#?}");
    }
}
