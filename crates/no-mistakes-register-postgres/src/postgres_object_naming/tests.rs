use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_object_naming.
#[test]
fn check_with_files_reads_a_prepared_catalog() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/object-naming/pass");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(
            "schemaCatalogPath: schema.json\npatterns:\n  table: '^[a-z][a-z0-9_]*$'\nplural:\n  enabled: true\n",
        )
        .unwrap(),
        ..RuleDef::default()
    });
    let findings = super::check_with_files(&root, &config, &[root.join("schema.json")]).unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
    let again = super::check_with_files(&root, &config, &[root.join("schema.json")]).unwrap();
    assert_eq!(findings, again);
}

#[test]
fn missing_catalog_file_is_an_error() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/object-naming/pass");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("schemaCatalogPath: missing.json").unwrap(),
        ..RuleDef::default()
    });
    let error = super::check_with_files(&root, &config, &[root.join("schema.json")]).unwrap_err();
    assert!(error.to_string().contains("missing.json"), "{error}");
}

#[test]
fn ignored_plural_patterns_only_count_when_suppressing_findings() {
    crate::tests::install_for_test();
    for (scenario, stale) in [
        ("used", false),
        ("stale", true),
        ("overlap", false),
        ("partial", false),
        ("disabled", false),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-object-naming/fixture")
            .join(format!("ignore-patterns-{scenario}"));
        let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
        let file = if scenario == "partial" {
            "schema.json"
        } else {
            "schema.sql"
        };
        let result = super::check_with_files(&root, &config, &[root.join(file)]);
        if scenario == "partial" {
            assert!(result
                .unwrap_err()
                .to_string()
                .contains("ordering-only coverage"));
            continue;
        }
        let findings = result.unwrap();
        assert_eq!(
            findings
                .iter()
                .any(|finding| finding.rule == "unused-allow-entry"),
            stale,
            "{scenario}: {findings:#?}"
        );
        assert!(
            !findings
                .iter()
                .any(|finding| finding.rule == super::RULE_ID),
            "{scenario}: {findings:#?}"
        );
    }
}

#[test]
fn failed_catalog_cannot_emit_stale_plural_patterns() {
    crate::tests::install_for_test();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-object-naming/fixture/ignore-patterns-invalid");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    assert!(super::check_with_files(&root, &config, &[root.join("schema.json")]).is_err());
}
