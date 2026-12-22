use super::calls;
use crate::test_support::rule_fixture_root;

#[test]
fn only_the_redirected_executor_loses_transaction_identity() {
    let path = rule_fixture_root("postgres-lock-written-rows-only")
        .join("rust-sqlx-loop-flow/src/flow.rs");
    let source = std::fs::read_to_string(path).unwrap();
    let parsed = calls(&source).unwrap();
    let find = |label: &str| {
        parsed
            .iter()
            .find(|call| {
                call.sql_text
                    .as_deref()
                    .is_some_and(|sql| sql.contains(label))
            })
            .unwrap()
    };
    let redirected = find("/* redirected */");
    assert_eq!(redirected.candidate_transactions.len(), 2);
    assert!(!redirected.executor_transaction_known);
    for label in ["/* prior */", "/* stable */", "/* outer */"] {
        assert!(find(label).executor_transaction_known, "{label}");
    }
    assert_eq!(
        find("/* dropped */").bound_parameters,
        find("/* saved */").bound_parameters
    );
    assert_ne!(
        find("/* executed */").bound_parameters,
        find("/* changed */").bound_parameters
    );
}

#[test]
fn macro_inputs() {
    let root = rule_fixture_root("postgres-conflict-ordering").join("macro-inputs");
    let read = |name: &str| calls(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap();
    let expressions = read("expressions.rs");
    assert_eq!(expressions.len(), 4);
    assert!(expressions[0]
        .sql_text
        .as_deref()
        .unwrap()
        .contains("ON CONFLICT"));
    for (call, sql) in expressions[1..]
        .iter()
        .zip(["SELECT 2", "SELECT 3", "SELECT 4"])
    {
        assert_eq!(call.sql_text.as_deref(), Some(sql));
    }
    let opaque = read("opaque.rs");
    assert_eq!(opaque.len(), 2);
    for (call, line) in opaque.iter().zip([3, 4]) {
        assert_eq!(call.line, line);
        assert_eq!(call.callee, "query");
        assert!(call.sql_text.is_none());
    }
}

// Execution collection is opt-in: a configuration without the
// unbounded-identifier rule collects the same calls but skips the execution
// records, so the other Rust SQL rules do not pay for them.
#[test]
fn executions_are_collected_only_when_requested() {
    let source = r#"
        async fn run(db: &sqlx::PgPool, user_table: &str) -> Result<(), sqlx::Error> {
            let sql = format!("SELECT id FROM {user_table}");
            sqlx::query(&sql).execute(db).await?;
            Ok(())
        }
        "#;
    let file = syn::parse_file(source).unwrap();
    let collected = super::parsed_file_collecting(&file, true).unwrap();
    let skipped = super::parsed_file_collecting(&file, false).unwrap();
    assert!(!collected.executions.is_empty());
    assert!(skipped.executions.is_empty());
    assert!(!skipped.calls.is_empty());
    // The shared call records every other Rust SQL rule reads stay exactly as
    // collected: skipping the execution records must not change one field.
    assert_eq!(
        format!("{:?}", collected.calls),
        format!("{:?}", skipped.calls)
    );
}
