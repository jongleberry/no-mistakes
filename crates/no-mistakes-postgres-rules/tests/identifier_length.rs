use no_mistakes_postgres_rules::identifier_length;
use no_mistakes_postgres_sql::{extract_migration_facts, SqlSchemaFileFacts};
use std::path::{Path, PathBuf};

fn read_migration(path: PathBuf) -> SqlSchemaFileFacts {
    let sql = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_migration_facts(&sql);
    facts.set_path(path);
    facts
}

fn fixture_root(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-identifier-length/fixture")
        .join(scenario)
}

#[test]
fn reports_declared_identifiers_exceeding_63_bytes_with_truncation() {
    let root = fixture_root("fail");
    let facts = read_migration(root.join("migrations/long.sql"));
    let findings = identifier_length::evaluate(&root, &[&facts], 63);
    assert!(
        findings.iter().any(|finding| {
            finding.rule == identifier_length::RULE_ID
                && finding.file == "migrations/long.sql"
                && finding.target.as_deref()
                    == Some("idx_invoice_line_items_account_id_created_at_status_currency_code")
                && finding
                    .message
                    .contains("PostgreSQL truncates identifiers longer than 63 bytes")
        }),
        "{findings:#?}"
    );
}

#[test]
fn accepts_identifiers_within_63_bytes() {
    let root = fixture_root("pass");
    let facts = read_migration(root.join("migrations/ok.sql"));
    assert!(identifier_length::evaluate(&root, &[&facts], 63).is_empty());
}

#[test]
fn custom_max_bytes_reports_configured_limit_and_truncates_utf8_safely() {
    let unit_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/identifier-length");
    let facts = read_migration(unit_dir.join("max-bytes.sql"));
    let findings = identifier_length::evaluate(&unit_dir, &[&facts], 10);
    assert!(
        !findings.is_empty()
            && findings
                .iter()
                .all(|finding| finding.message.contains("exceeds configured maxBytes 10")),
        "{findings:#?}"
    );
    assert_eq!(identifier_length::truncate_identifier("id", 63), "id");
    assert_eq!(identifier_length::truncate_identifier("aéé", 2), "a");
    assert_eq!(identifier_length::truncate_identifier("aéé", 3), "aé");
}
