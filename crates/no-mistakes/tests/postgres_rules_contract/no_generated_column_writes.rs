use super::{run_filesystem_rules, Path};

#[test]
fn prepared_generated_writes_cover_insert_update_upsert_and_merge() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-generated-column-writes/fixture");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let mut files = std::collections::BTreeSet::new();
    for finding in &findings {
        assert_eq!(finding.rule, "postgres-no-generated-column-writes");
        assert_eq!(finding.import.as_deref(), Some("items.created_at"));
        assert_eq!(finding.target.as_deref(), Some("created_at"));
        files.insert(finding.file.as_str());
    }
    assert_eq!(
        files,
        std::collections::BTreeSet::from([
            "fail-insert-cols.ts",
            "fail-insert-columnless.ts",
            "fail-merge.sql",
            "fail-update.ts",
            "fail-upsert.ts"
        ])
    );
}
