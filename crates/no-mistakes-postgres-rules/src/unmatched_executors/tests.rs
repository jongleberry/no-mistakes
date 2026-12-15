use super::*;

#[test]
fn a_factory_match_cannot_satisfy_a_type_or_vice_versa() {
    let names = vec![
        "openTransaction".to_string(),
        "TransactionQuery".to_string(),
    ];
    let profile = EmbeddedSqlOptions {
        executor_factory_names: names.clone(),
        executor_type_names: names,
        ..Default::default()
    };
    let matches = ExecutorMatches {
        scanned: 2,
        factories: BTreeSet::from(["openTransaction".into()]),
        types: BTreeSet::from(["TransactionQuery".into()]),
    };
    let findings = check(
        "postgres-lock-ordering",
        "config.yml",
        "@example/db",
        &profile,
        &matches,
    );
    assert_eq!(findings.len(), 2);
    assert!(findings[0]
        .message
        .contains("executorFactoryNames entry `TransactionQuery`"));
    assert!(findings[1]
        .message
        .contains("executorTypeNames entry `openTransaction`"));
    assert!(findings[1].message.contains("2 file(s)"));
}
