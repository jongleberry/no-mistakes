use super::{run_filesystem_rules, Path};

#[test]
fn callback_semicolons_preserve_the_reason_on_the_correct_helper() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-reason/fixture");
    let findings = run_filesystem_rules(&root.join("callback-semicolons"), None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.rule, "postgres-lock-reason");
    assert_eq!(finding.file, "locks.ts");
    assert_eq!(finding.line, 14);
    assert_eq!(finding.target.as_deref(), Some("helper"));
    let safe = run_filesystem_rules(&root.join("pass"), None).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}
