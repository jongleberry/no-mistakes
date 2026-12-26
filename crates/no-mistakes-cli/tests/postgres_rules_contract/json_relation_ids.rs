use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn prepared_json_relation_ids_dispatch_preserves_write_and_fingerprint_findings() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-json-relation-ids");
    let root = base.join("fixture");

    let writes = run_filesystem_rules(&root, Some(&root.join("no-mistakes.low.yml"))).unwrap();
    let write_sites: Vec<_> = writes
        .iter()
        .filter(|finding| finding.rule == "postgres-json-relation-ids")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        write_sites,
        [
            ("db/fail.sql", 3, Some("column:orders.details")),
            ("db/fail.sql", 4, Some("column:orders.details")),
        ]
    );

    let fingerprints =
        run_filesystem_rules(&root, Some(&base.join("configs/fingerprint.yml"))).unwrap();
    let fingerprint_sites: Vec<_> = fingerprints
        .iter()
        .filter(|finding| finding.rule == "postgres-json-relation-ids")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        fingerprint_sites,
        [
            (
                "schema.json",
                82,
                Some("column:invoices.fingerprint_sha256")
            ),
            (
                "schema.json",
                82,
                Some("column:invoices.fingerprint_sha256")
            ),
            ("schema.json", 85, Some("column:invoices.document_sha256")),
        ]
    );
}
