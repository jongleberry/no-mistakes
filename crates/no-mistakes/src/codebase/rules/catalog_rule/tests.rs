use super::specs::{db_spec, spec, CATALOG_RULE_SPECS};
use super::*;
use crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS;
use std::collections::BTreeSet;

#[test]
fn specs_cover_every_schema_catalog_rule_without_duplicates() {
    let spec_ids: Vec<_> = CATALOG_RULE_SPECS.iter().map(|spec| spec.rule_id).collect();
    let unique_specs: BTreeSet<_> = spec_ids.iter().copied().collect();
    let expected: BTreeSet<_> = SCHEMA_CATALOG_RULE_IDS.iter().copied().collect();
    assert_eq!(spec_ids.len(), unique_specs.len());
    assert_eq!(unique_specs, expected);
}

#[test]
fn catalog_rule_spec_exposes_offline_and_unknown_defaults() {
    let fallback = catalog_rule_spec("nonexistent-rule");
    assert_eq!(fallback.coverage, CatalogCoverageRequirement::Complete);
    assert!(!fallback.requires_database);
    let mut rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-sql-shape-policy\noptions:\n  bannedShapes: [disjoint-target-or]\n",
    )
    .unwrap();
    let cloned = rule.clone();
    assert_eq!(
        (catalog_rule_spec(&rule.rule).prepare_offline)(&mut rule, &cloned),
        OfflineOutcome::Skip
    );
    let constructed = spec("custom-rule", CatalogCoverageRequirement::Ordering);
    assert_eq!(constructed.rule_id, "custom-rule");
    assert_eq!(constructed.coverage, CatalogCoverageRequirement::Ordering);
    assert!(!constructed.requires_database);
    let constructed_db = db_spec("custom-db", CatalogCoverageRequirement::Complete, true);
    assert!(constructed_db.requires_database);
    assert!(constructed_db.requires_database_indexes);
}
