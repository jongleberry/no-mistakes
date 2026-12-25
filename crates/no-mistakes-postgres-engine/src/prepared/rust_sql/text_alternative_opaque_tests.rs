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
    out
}

// An opaque sibling never erases the proven composition: the known text stays
// as an alternative next to an unknown one, for each control-flow shape.
#[test]
fn an_opaque_branch_never_erases_the_proven_text() {
    for (name, composition) in [
        ("if", r#"if flag { sql = opaque_sql(); }"#),
        ("loop", r#"while flag { sql = opaque_sql(); break; }"#),
    ] {
        let source = format!(
            r#"
            async fn run(db: &sqlx::PgPool, table: &str, flag: bool) -> Result<(), sqlx::Error> {{
                let mut sql = format!("SELECT * FROM {{}}", table);
                {composition}
                sqlx::query(&sql).execute(db).await?;
                Ok(())
            }}
            "#
        );
        assert_eq!(targets(&executions(&source)), ["table"], "{name}");
    }
}

#[test]
fn an_opaque_else_or_match_arm_keeps_the_known_text() {
    let else_case = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, flag: bool) -> Result<(), sqlx::Error> {
            let mut sql = format!("SELECT * FROM {}", table);
            if flag {
                sql = format!("SELECT id FROM {} WHERE id = 1", table);
            } else {
                sql = opaque_sql();
            }
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&else_case), ["table"]);
    let match_case = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, flag: bool) -> Result<(), sqlx::Error> {
            let sql = match flag {
                true => format!("SELECT * FROM {}", table),
                false => opaque_sql(),
            };
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&match_case), ["table"]);
}

#[test]
fn the_unknown_alternative_alone_gives_no_finding_and_a_bounded_twin_is_clean() {
    // Both branches opaque: nothing is proven, and the unknown text on its
    // own produces neither a finding nor an origin.
    let opaque = executions(
        r#"
        async fn run(db: &sqlx::PgPool, table: &str, flag: bool) -> Result<(), sqlx::Error> {
            let mut sql = format!("SELECT * FROM {}", table);
            if flag { sql = opaque_sql(); } else { sql = also_opaque(); }
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&opaque), Vec::<String>::new());
    let bounded = executions(
        r#"
        async fn run(db: &sqlx::PgPool, flag: bool) -> Result<(), sqlx::Error> {
            let mut sql = "SELECT * FROM fixture_table".to_owned();
            if flag { sql = opaque_sql(); }
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#,
    );
    assert_eq!(targets(&bounded), Vec::<String>::new());
}
