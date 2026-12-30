use super::*;
use no_mistakes_core::codebase::postgres::extract_migration_facts;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;

mod body_policy;
mod copy_tests;
mod original_heads;
mod procedural_tests;
mod recursive_heads;
mod unsupported_policy;

// Output cases moved to cli_postgres_snapshot_unanalyzable_schema.

fn fixture() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-ddl-unanalyzable")
}

#[test]
fn query_only_rules_do_not_request_schema_diagnostics() {
    crate::tests::install_for_test();
    let root = fixture();
    let config = load_v2_config(&root, Some(&root.join("report.yml"))).unwrap();
    let output = diagnostics_for_rule(
        &root,
        &config,
        &[root.join("migrations/001.sql")],
        &CheckFactMap::default(),
        "postgres-no-offset",
    )
    .unwrap();
    assert!(output.findings.is_empty());
    assert!(output.advisories.is_empty());
}

fn prepared(root: &Path, config_name: &str) -> (NoMistakesConfig, Vec<PathBuf>, CheckFactMap) {
    let config = load_v2_config(root, Some(&root.join(config_name))).unwrap();
    let files = vec![root.join("migrations/001.sql")];
    let sources = source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        root, &files, sources, &config, RULE_IDS,
    )
    .unwrap();
    (config, files, facts)
}

#[test]
fn static_execute_markers_match_direct_and_prepared_schema_facts() {
    crate::tests::install_for_test();
    let root = fixture().join("dynamic");
    let sql = std::fs::read_to_string(root.join("migrations/001.sql")).unwrap();
    let direct = extract_migration_facts(&sql).unanalyzable_statements;
    assert_eq!(direct.len(), 1, "{direct:?}");
    assert_eq!(direct[0].line, 2);
    assert!(direct[0].head.starts_with("ALTER TABLE"));
    let (_, files, facts) = prepared(&root, "report.yml");
    let projected = &facts
        .postgres_schema_file(&files[0])
        .unwrap()
        .unanalyzable_statements;
    assert_eq!(projected, &direct);
}

#[test]
fn valid_static_execute_has_no_marker_but_unknown_execute_remains_opaque() {
    crate::tests::install_for_test();
    for (name, count) in [("dynamic-valid", 0), ("dynamic-unknown", 1)] {
        let root = fixture().join(name);
        let sql = std::fs::read_to_string(root.join("migrations/001.sql")).unwrap();
        let direct = extract_migration_facts(&sql).unanalyzable_statements;
        assert_eq!(direct.len(), count, "{name}: {direct:?}");
        if name == "dynamic-unknown" {
            assert!(direct[0].head.contains("EXECUTE"));
        }
        let (_, files, facts) = prepared(&root, "report.yml");
        assert_eq!(
            &facts
                .postgres_schema_file(&files[0])
                .unwrap()
                .unanalyzable_statements,
            &direct,
            "{name}"
        );
    }
}

#[test]
fn line_suppressions_apply_to_marker_findings() {
    crate::tests::install_for_test();
    let root = fixture().join("suppress");
    let (config, files, facts) = prepared(&root, "report.yml");
    let mut findings = diagnostics(&root, &config, &files, &facts)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 3);
    let sources = source_store_for_files(&files);
    suppress_rule_findings_with_sources(&root, &mut findings, &sources);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 4);
}

#[test]
fn readable_schema_rules_keep_their_source_failure_tolerance() {
    crate::tests::install_for_test();
    let root = fixture().join("unreadable");
    let config = load_v2_config(&root, Some(&root.join("report.yml"))).unwrap();
    let files = vec![root.join("migrations/bad.sql")];
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &files,
        source_store_for_files(&files),
        &config,
        &[
            "postgres-idempotent-insert",
            "postgres-no-generated-column-writes",
        ],
    )
    .unwrap();
    let output = diagnostics(&root, &config, &files, &facts).unwrap();
    assert!(output.findings.is_empty());
    assert!(output.advisories.is_empty());
}
