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
