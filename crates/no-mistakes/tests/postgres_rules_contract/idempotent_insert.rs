use super::{run_filesystem_rules, Path};

#[test]
fn prepared_idempotent_insert_preserves_replay_diagnostics() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-idempotent-insert/fixture");
    let findings = run_filesystem_rules(&cases.join("fail-volatile"), None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.rule, "postgres-idempotent-insert");
    assert_eq!(finding.target.as_deref(), Some("insert"));
    assert_eq!(finding.file, "sql/001.sql");
    assert_eq!(finding.line, 1);
    assert!(finding.message.contains("volatile value (now)"));
    let safe = run_filesystem_rules(&cases.join("pass-do-nothing"), None).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}
