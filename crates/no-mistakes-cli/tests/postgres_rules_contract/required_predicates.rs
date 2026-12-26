use super::{run_filesystem_rules, Path};

#[test]
fn prepared_required_predicates_preserve_missing_filters_and_suppressions() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-required-predicates/fixture");
    let findings = run_filesystem_rules(&cases.join("fail"), None).unwrap();
    let missing = findings.iter().find(|f| f.file == "sql/001.sql").unwrap();
    assert_eq!(missing.rule, "postgres-required-predicates");
    assert_eq!(missing.line, 1);
    assert!(missing.message.contains("parent_id IS NOT NULL"));
    assert!(!findings.iter().any(|f| f.file == "sql/disabled.sql"));
    let safe = run_filesystem_rules(&cases.join("pass"), None).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}
