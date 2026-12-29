use super::*;
use crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS;
use std::collections::BTreeSet;

#[path = "rule_selectors_tests/selection.rs"]
mod selection;

#[test]
fn every_configurable_rule_has_exactly_one_file_classification() {
    let mut classified = BTreeSet::new();
    for id in local::IDS.iter().chain(shared::IDS) {
        assert!(classified.insert(*id), "duplicate classification for {id}");
    }
    assert_eq!(classified, configurable_rule_ids().collect());
}

#[test]
fn every_configurable_rule_declares_exactly_one_group() {
    let configurable: BTreeSet<&str> = configurable_rule_ids().collect();
    let mut grouped = BTreeSet::new();
    for group in RuleGroup::ALL {
        let members = rules_in_group(*group);
        assert!(
            !members.is_empty(),
            "group `{}` must have at least one rule",
            group.as_str()
        );
        let mut sorted = members.to_vec();
        sorted.sort_unstable();
        assert_eq!(
            members,
            sorted.as_slice(),
            "group `{}` rules must stay sorted",
            group.as_str()
        );
        for rule_id in members {
            assert!(
                grouped.insert(*rule_id),
                "duplicate group declaration for `{rule_id}`"
            );
            assert_eq!(rule_group(rule_id), Some(*group));
        }
    }
    let missing: Vec<_> = configurable.difference(&grouped).copied().collect();
    let extra: Vec<_> = grouped.difference(&configurable).copied().collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "rule groups drifted from configurable_rule_ids:\nmissing: {missing:?}\nextra: {extra:?}"
    );
    assert_eq!(
        rule_group("workflow-topology-policy"),
        Some(RuleGroup::GithubActions)
    );
    assert_eq!(rule_group("agents-md-max-size"), Some(RuleGroup::Docs));
    assert_eq!(rule_group("unique-exports"), Some(RuleGroup::Typescript));
    assert_eq!(
        rule_group("bash-empty-array-nounset"),
        Some(RuleGroup::Shell)
    );
    assert_eq!(rule_group("unknown-rule-id"), None);
}

#[test]
fn schema_catalog_rules_are_registered_and_declare_their_requirement() {
    assert_eq!(SCHEMA_CATALOG_RULE_IDS.len(), 31);
    for rule_id in SCHEMA_CATALOG_RULE_IDS {
        assert!(
            configurable_rule_ids().any(|id| id == *rule_id),
            "{rule_id} must be registered"
        );
        assert_eq!(
            rule_requirements(rule_id),
            &[RuleRequirement::SchemaCatalogPath],
            "{rule_id} must declare requires:schemaCatalogPath"
        );
    }
    assert!(rule_requirements("agents-md-max-size").is_empty());
}

#[test]
fn parses_rule_ids_groups_and_requirements_and_rejects_unknown_selectors() {
    assert_eq!(
        RuleSelector::parse("postgres-object-naming").unwrap(),
        RuleSelector::RuleId("postgres-object-naming".to_owned())
    );
    assert_eq!(
        RuleSelector::parse("requires:schemaCatalogPath").unwrap(),
        RuleSelector::Requires(RuleRequirement::SchemaCatalogPath)
    );
    assert_eq!(
        RuleSelector::Requires(RuleRequirement::SchemaCatalogPath).label(),
        "requires:schemaCatalogPath"
    );
    assert_eq!(
        RuleSelector::parse("group:postgres").unwrap(),
        RuleSelector::Group(RuleGroup::Postgres)
    );
    assert_eq!(
        RuleSelector::Group(RuleGroup::GithubActions).label(),
        "group:github-actions"
    );
    assert!(RuleSelector::Group(RuleGroup::GithubActions).matches("workflow-topology-policy"));
    assert!(!RuleSelector::Group(RuleGroup::GithubActions).matches("postgres-object-naming"));

    let bad_group = RuleSelector::parse("group:databases")
        .unwrap_err()
        .to_string();
    assert!(
        bad_group.contains("unknown rule group `databases`"),
        "{bad_group}"
    );
    assert!(bad_group.contains("postgres"), "{bad_group}");
    assert!(bad_group.contains("github-actions"), "{bad_group}");
    assert!(bad_group.contains("typescript"), "{bad_group}");

    let empty_group = RuleSelector::parse("group:").unwrap_err().to_string();
    assert!(
        empty_group.contains("unknown rule group ``"),
        "{empty_group}"
    );

    let bad_req = RuleSelector::parse("requires:database")
        .unwrap_err()
        .to_string();
    assert!(
        bad_req.contains("unknown rule requirement `database`"),
        "{bad_req}"
    );
    assert!(bad_req.contains("schemaCatalogPath"), "{bad_req}");

    let empty_req = RuleSelector::parse("requires:").unwrap_err().to_string();
    assert!(
        empty_req.contains("unknown rule requirement ``"),
        "{empty_req}"
    );

    let typo = RuleSelector::parse("postgres-object-namng")
        .unwrap_err()
        .to_string();
    assert!(
        typo.contains("unknown rule selector `postgres-object-namng`"),
        "{typo}"
    );
    assert!(
        typo.contains("Did you mean `postgres-object-naming`?"),
        "{typo}"
    );

    let empty = RuleSelector::parse("").unwrap_err().to_string();
    assert!(empty.contains("unknown rule selector ``"), "{empty}");
    assert!(empty.contains("group:<name>"), "{empty}");
    assert!(empty.contains("requires:<requirement>"), "{empty}");
}
