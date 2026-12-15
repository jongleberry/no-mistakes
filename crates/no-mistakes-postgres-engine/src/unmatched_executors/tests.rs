use super::*;
use crate::{
    embedded::extract_embedded_sql_from_source, test_support::rule_fixture_root, EmbeddedSqlOptions,
};

#[test]
fn counts_files_and_deduplicates_imported_names() {
    let path = rule_fixture_root("postgres-lock-ordering")
        .join("fail-unmatched-executor-names/src/lock.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let profile = EmbeddedSqlOptions {
        import_specifier: "@example/db".into(),
        executor_factory_names: vec!["openTransaction".into(), "openTransacton".into()],
        executor_type_names: vec!["TransactionQuery".into()],
        ..Default::default()
    };
    let file = extract_embedded_sql_from_source(&path, &source, &profile);
    let mut matches = ExecutorMatches::default();
    matches.record(&file);
    matches.record(&file);
    assert_eq!(matches.scanned, 2);
    assert_eq!(
        matches.factories,
        BTreeSet::from(["openTransaction".into()])
    );
    assert_eq!(matches.types, BTreeSet::from(["TransactionQuery".into()]));
}
