use super::RULES;
use no_mistakes_core::codebase::rules::rule_set::PostgresFilesystemRequest;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

#[test]
fn registered_postgres_rules_dispatch_cleanly_for_empty_config() {
    let config = NoMistakesConfig::default();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let result = (RULES.run_filesystem)(PostgresFilesystemRequest {
        rule_id: "postgres-no-add-column",
        root: Path::new("."),
        config: &config,
        files: &[],
        sources: &sources,
        facts: None,
        import_scope: None,
        defer_suppression: false,
    });
    assert!(result.expect("postgres rule handled").unwrap().is_empty());
    assert!((RULES.lock_inventory.require_standalone_application)(&config).is_err());
}
