use super::scan;
use crate::json_relation_ids::{compile_options, RuleOptions, RULE_ID};
use no_mistakes_postgres_engine::SchemaCatalog;

fn compile(yaml: &str) -> crate::json_relation_ids::CompiledOptions {
    let opts: RuleOptions = serde_yaml::from_str(yaml).unwrap();
    compile_options(&opts).unwrap()
}

#[test]
fn reports_unique_fingerprint_columns_and_respects_allowlist() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/schema.json"
    ))
    .unwrap();
    let opts = compile("fingerprintNamePattern: '_sha256$'");
    let findings = scan(&opts, &catalog, "schema.json", &|_, _| false);
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert!(findings.iter().all(|finding| finding.rule == RULE_ID));
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.target.as_deref())
            .collect::<Vec<_>>(),
        [
            Some("column:invoices.document_sha256"),
            Some("column:invoices.fingerprint_sha256"),
            Some("column:invoices.fingerprint_sha256"),
        ]
    );
    let filtered = scan(&opts, &catalog, "schema.json", &|table, col| {
        table == "invoices" && col == "fingerprint_sha256"
    });
    assert_eq!(filtered.len(), 1);
    assert_eq!(
        filtered[0].target.as_deref(),
        Some("column:invoices.document_sha256")
    );
}

#[test]
fn expression_indexes_match_only_real_column_references() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/schema-expression-index.json"
    ))
    .unwrap();
    let opts = compile("fingerprintNamePattern: '_sha256$'");
    let findings = scan(&opts, &catalog, "schema-expression-index.json", &|_, _| {
        false
    });
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0].message.contains("invoices_lower_hash_key"));
    assert_eq!(
        findings[0].target.as_deref(),
        Some("column:invoices.document_sha256")
    );
}

#[test]
fn skips_scan_when_fingerprint_pattern_is_unset() {
    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-json-relation-ids/fixture/schema.json"
    ))
    .unwrap();
    let opts = compile("idKeyPattern: 'Id$'");
    assert!(scan(&opts, &catalog, "schema.json", &|_, _| false).is_empty());
}
