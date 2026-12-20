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
