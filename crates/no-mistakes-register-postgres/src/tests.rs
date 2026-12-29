use super::{validate::SCHEMA_VALIDATORS, RULES};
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

#[test]
fn registered_postgres_schema_rules_dispatch_with_and_without_prepared_facts() {
    let config = NoMistakesConfig::default();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let facts = CheckFactMap::default();
    let mut ids = BTreeSet::new();
    for &(rule_id, _) in SCHEMA_VALIDATORS {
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
                result.expect("schema rule handled").unwrap().is_empty(),
                "{rule_id}"
            );
        }
    }
    assert_eq!(ids.len(), 22);
    assert!((RULES.lock_inventory.require_standalone_application)(&config).is_err());
}

#[test]
fn schema_validators_reject_invalid_options_for_all_22_rules() {
    let config = NoMistakesConfig::default();
    let context = ValidationContext {
        root: Path::new("."),
        config: &config,
    };
    for &(rule_id, _) in SCHEMA_VALIDATORS {
        let rule = RuleDef {
            rule: rule_id.to_string(),
            options: no_mistakes_rule_kernel::config::rules::RuleOptions::new(false).unwrap(),
            ..Default::default()
        };
        let result = (RULES.validate)(&rule, &context).expect("schema rule validated");
        assert!(result.is_err(), "{rule_id} must reject boolean options");
    }
}
