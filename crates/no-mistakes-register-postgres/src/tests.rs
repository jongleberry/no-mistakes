use super::{validate::SCHEMA_VALIDATORS, validate_embedded::EMBEDDED_VALIDATORS, RULES};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::rule_set::{self, PostgresFilesystemRequest};
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::ValidationContext;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn install_for_test() {
    rule_set::install_postgres_for_test(&RULES);
}

pub(crate) fn fixture_rule_options(yaml: &str) -> serde_yaml::Value {
    let mut options: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
    if options.is_null() {
        options = serde_yaml::Value::Mapping(Default::default());
    }
    let map = options.as_mapping_mut().expect("fixture options mapping");
    map.entry(serde_yaml::Value::String("importSpecifier".into()))
        .or_insert_with(|| serde_yaml::Value::String("@example/db".into()));
    options
}

#[test]
fn registered_postgres_rules_dispatch_with_and_without_prepared_facts() {
    let config = NoMistakesConfig::default();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let facts = CheckFactMap::default();
    let mut ids = BTreeSet::new();
    for &(rule_id, _) in SCHEMA_VALIDATORS.iter().chain(EMBEDDED_VALIDATORS.iter()) {
        assert!(ids.insert(rule_id), "duplicate validator for {rule_id}");
        for facts in [None, Some(&facts)] {
            let result = (RULES.run_filesystem)(PostgresFilesystemRequest {
                rule_id,
                root: Path::new("."),
                config: &config,
                files: &[],
                sources: &sources,
                facts,
                import_scope: None,
                defer_suppression: false,
            });
            assert!(
                result.expect("registered rule handled").unwrap().is_empty(),
                "{rule_id}"
            );
        }
    }
    assert_eq!(ids.len(), 24);
    let lock_reason = (RULES.run_diagnostics)(PostgresFilesystemRequest {
        rule_id: crate::postgres_lock_reason::RULE_ID,
        root: Path::new("."),
        config: &config,
        files: &[],
        sources: &sources,
        facts: Some(&facts),
        import_scope: None,
        defer_suppression: false,
    });
    assert!(lock_reason
        .expect("lock-reason diagnostics handled")
        .unwrap()
        .findings
        .is_empty());
    assert!((RULES.lock_inventory.require_standalone_application)(&config).is_err());
}

#[test]
fn registered_validators_reject_invalid_options_for_all_25_rules() {
    let config = NoMistakesConfig::default();
    let context = ValidationContext {
        root: Path::new("."),
        config: &config,
    };
    for rule_id in SCHEMA_VALIDATORS
        .iter()
        .chain(EMBEDDED_VALIDATORS.iter())
        .map(|(id, _)| *id)
        .chain(std::iter::once(crate::postgres_lock_reason::RULE_ID))
    {
        let rule = RuleDef {
            rule: rule_id.to_string(),
            options: serde_yaml::Value::Bool(false),
            ..Default::default()
        };
        let result = (RULES.validate)(&rule, &context).expect("registered rule validated");
        assert!(result.is_err(), "{rule_id} must reject boolean options");
    }
}
