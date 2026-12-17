use super::super::{compile_options, Options};
use std::path::Path;

#[test]
fn scanning_requires_prepared_facts() {
    let options: Options = serde_yaml::from_str("schemaCatalogPath: schema.json").unwrap();
    let compiled = compile_options(&options).unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let anchor = crate::codebase::rules::config_diagnostic::ConfigAnchor::fallback();
    let rule = crate::config::v2::schema::RuleDef::default();
    let config = crate::config::v2::NoMistakesConfig::default();
    let audit = crate::codebase::rules::allow_audit::AllowAudit::new(
        Path::new("."),
        &config,
        &rule,
        Some(&sources),
        "allow",
        0,
    );
    let error = super::super::scan::scan(
        Path::new("."),
        &compiled,
        &[],
        &sources,
        None,
        super::super::scan::ScanRuleContext {
            anchor: &anchor,
            rule: &rule,
            audit: &audit,
        },
    )
    .err()
    .unwrap();
    assert!(error
        .to_string()
        .contains("prepared PostgreSQL facts are required"));
}
