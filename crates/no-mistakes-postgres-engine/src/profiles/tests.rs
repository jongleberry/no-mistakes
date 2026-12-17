use super::*;

#[test]
fn profiles_carry_scoped_executor_options_sorted_and_distinct() {
    let profiles = [
        EmbeddedSqlRuleOptions {
            import_specifier: Some("@example/db".into()),
            executor_factory_names: vec!["b".into(), "a".into()],
            executor_type_names: vec!["T".into(), "T".into()],
            ..Default::default()
        },
        EmbeddedSqlRuleOptions {
            import_specifier: Some("@example/db".into()),
            ..Default::default()
        },
    ]
    .iter()
    .map(base_profile)
    .collect::<std::collections::BTreeSet<_>>();
    // Scoped options make a distinct projection from the plain module profile.
    assert_eq!(profiles.len(), 2);
    let scoped = profiles
        .iter()
        .find(|profile| !profile.executor_factory_names.is_empty())
        .unwrap();
    assert_eq!(scoped.executor_factory_names, ["a", "b"]);
    assert_eq!(scoped.executor_type_names, ["T"]);
}

#[test]
fn rust_transaction_rules_admit_only_sqlx_lock_and_annotation() {
    let sqlx = EmbeddedSqlOptions::configured("sqlx", &["query".to_string()]);
    let mut unnamed = sqlx.clone();
    unnamed.executor_names.clear();
    let other = EmbeddedSqlOptions::configured("psycopg", &["query".to_string()]);
    assert!(admits_rust_transaction_rules(
        "postgres-lock-written-rows-only",
        &sqlx
    ));
    assert!(admits_rust_transaction_rules(
        "postgres-require-query-annotation",
        &sqlx
    ));
    assert!(!admits_rust_transaction_rules(
        "postgres-bounded-statements",
        &sqlx
    ));
    assert!(!admits_rust_transaction_rules(
        "postgres-lock-written-rows-only",
        &unnamed
    ));
    assert!(!admits_rust_transaction_rules(
        "postgres-require-query-annotation",
        &other
    ));
}
