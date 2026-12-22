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
fn a_parameter_reaching_a_local_keeps_its_origin() {
    for (name, prologue) in [
        ("let copy", r#"let table = user_table;"#),
        ("to_string", r#"let table = user_table.to_string();"#),
        ("to_owned", r#"let table = user_table.to_owned();"#),
        ("clone", r#"let table = user_table.clone();"#),
        ("as_str", r#"let table = user_table.as_str();"#),
        ("String::from", r#"let table = String::from(user_table);"#),
        ("plain assignment", r#"let mut table = "items"; table = user_table;"#),
        (
            "assignment copy method",
            r#"let mut table = "items"; table = user_table.to_string();"#),
    ] {
        let source = wrap(&format!(
            r#"
            {prologue}
            let sql = format!("SELECT * FROM {{table}}");
            "#
        ));
        assert_eq!(targets(&executions(&source)), ["user_table"], "{name}");
    }
}

// An integer-typed parameter through the same copies stays clean.
#[test]
fn an_integer_parameter_through_the_same_copies_is_clean() {
    for (name, prologue) in [
        ("let copy", r#"let table = user_id;"#),
        ("to_string", r#"let table = user_id.to_string();"#),
        ("clone", r#"let table = user_id.clone();"#),
        ("String::from", r#"let table = String::from(user_id);"#),
    ] {
        let source = format!(
            r#"
            async fn run(db: &sqlx::PgPool, user_id: u32, flag: bool) -> Result<(), sqlx::Error> {{
                {prologue}
                let sql = format!("SELECT * FROM items WHERE id = {{table}}");
                sqlx::query(&sql).execute(db).await?;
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

// Joining a parameter with known text in a branch keeps both compositions:
// the literal order and the parameter order both report the origin.
#[test]
fn a_branch_join_with_a_parameter_keeps_both_sides_in_either_order() {
    for (name, prologue) in [
        (
            "literal first, parameter in branch",
            r#"let mut table = "items"; if flag { table = user_table; }"#,
        ),
        (
            "parameter first, literal in branch",
            r#"let mut table = user_table; if flag { table = "items"; }"#,
        ),
        (
            "copy method in branch",
            r#"let mut table = "items"; if flag { table = user_table.to_string(); }"#,
        ),
        (
            "match arm",
            r#"let mut table = "items"; match flag { true => { table = user_table; } false => {} }"#,
        ),
        (
            "loop",
            r#"let mut table = "items"; while flag { table = user_table; break; }"#,
        ),
    ] {
        let source = wrap(&format!(
            r#"
            {prologue}
            let sql = format!("SELECT * FROM {{table}}");
            "#
        ));
        assert_eq!(targets(&executions(&source)), ["user_table"], "{name}");
    }
}

// Two different parameters joined in a branch keep both origins.
#[test]
fn two_different_parameters_joined_keep_both_origins() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str, other_table: &str, flag: bool) -> Result<(), sqlx::Error> {
            let mut table = user_table;
            if flag { table = other_table; }
            let sql = format!("SELECT * FROM {table}");
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#;
    assert_eq!(
        targets(&executions(source)),
        ["other_table", "user_table"]
    );
}

// A match expression over differing literals keeps each one as an
// alternative, so a parameter concatenated behind it is still reported.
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
