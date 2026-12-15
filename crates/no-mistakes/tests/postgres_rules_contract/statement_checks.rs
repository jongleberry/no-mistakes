use super::{run_filesystem_rules, Path};

#[test]
fn prepared_locks_keep_the_directive_local_to_the_exempt_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-ordering/fixture/fail");
    let findings = run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "postgres-lock-ordering");
    assert_eq!(findings[0].file, "src/lock.ts");
    assert_eq!(findings[0].line, 4);
    assert_eq!(findings[0].target.as_deref(), Some("lock-ordering"));
}

#[test]
fn prepared_lookups_report_each_repeated_relation_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-duplicate-keyed-lookups");
    let config = root.join("configs/enabled-sql.yml");
    let findings =
        run_filesystem_rules(&root.join("fixture/scalar-subqueries"), Some(&config)).unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, "postgres-no-duplicate-keyed-lookups");
            assert_eq!(finding.file, "queries/check.sql");
            finding.target.as_deref()
        })
        .collect();
    assert_eq!(targets, [Some("accounts"), Some("profiles")]);
    let safe = run_filesystem_rules(&root.join("fixture/pass"), Some(&config)).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}
