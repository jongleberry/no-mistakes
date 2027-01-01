use super::super::{compile_options, Options};
use std::path::Path;

#[test]
fn scanning_requires_prepared_facts() {
    let options: Options = serde_yaml::from_str("schemaCatalogPath: schema.json").unwrap();
    let compiled = compile_options(&options).unwrap();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let anchor = no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor::fallback();
    let error = super::super::scan::scan(Path::new("."), &compiled, &[], &sources, None, &anchor)
        .err()
        .unwrap();
    assert!(error
        .to_string()
        .contains("prepared PostgreSQL facts are required"));
}
