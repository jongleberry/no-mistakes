use super::*;
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn skip_wins_over_only_and_deduplicates_repeated_selectors() {
    let selection = RuleSelection::parse(
        &[
            "requires:schemaCatalogPath".to_owned(),
            "requires:schemaCatalogPath".to_owned(),
        ],
        &["postgres-object-naming".to_owned()],
    )
    .unwrap();
    assert!(!selection.is_empty());
    assert!(selection.has_only());
    assert_eq!(
        selection.skip_decision("postgres-object-naming"),
        Some((
            SkippedRuleReason::MatchedSkip,
            "postgres-object-naming".to_owned()
        ))
    );
    assert_eq!(selection.skip_decision("postgres-column-naming"), None);
    assert_eq!(
        selection.skip_decision("agents-md-max-size"),
        Some((
            SkippedRuleReason::ExcludedByOnly,
            "requires:schemaCatalogPath".to_owned()
        ))
    );

    let multi_only = RuleSelection::parse(
        &[
            "agents-md-max-size".to_owned(),
            "postgres-object-naming".to_owned(),
        ],
        &[],
    )
    .unwrap();
    assert_eq!(
        multi_only.skip_decision("postgres-column-naming"),
        Some((
            SkippedRuleReason::ExcludedByOnly,
            "agents-md-max-size, postgres-object-naming".to_owned()
        ))
    );
}

#[test]
fn apply_to_config_skips_only_active_rules_and_deduplicates_by_rule_id() {
    let mut config = NoMistakesConfig {
        rules: vec![
            RuleDef {
                rule: "agents-md-max-size".to_owned(),
                scope: Some(RuleScope::Repository),
                ..Default::default()
            },
            RuleDef {
                rule: "postgres-object-naming".to_owned(),
                scope: Some(RuleScope::Repository),
                ..Default::default()
            },
            RuleDef {
                rule: "postgres-object-naming".to_owned(),
                scope: Some(RuleScope::Repository),
                ..Default::default()
            },
            RuleDef {
                rule: "postgres-column-naming".to_owned(),
                enabled: false,
                scope: Some(RuleScope::Repository),
                ..Default::default()
            },
            RuleDef {
                rule: "postgres-array-columns".to_owned(),
                projects: vec!["unconfigured-project".to_owned()],
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let empty = RuleSelection::parse(&[], &[]).unwrap();
    empty.apply_to_config(Path::new("."), &mut config, &[]);
    assert!(config.skipped_rules.is_empty());
    assert!(!config.only_rules_selected);

    let skip_catalog =
        RuleSelection::parse(&[], &["requires:schemaCatalogPath".to_owned()]).unwrap();
    skip_catalog.apply_to_config(Path::new("."), &mut config, &[]);
    assert!(!config.only_rules_selected);
    assert!(config.rules[0].enabled);
    assert!(!config.rules[1].enabled);
    assert!(!config.rules[2].enabled);
    assert_eq!(
        config.skipped_rules,
        vec![SkippedRule {
            rule: "postgres-object-naming".to_owned(),
            reason: SkippedRuleReason::MatchedSkip,
            selector: "requires:schemaCatalogPath".to_owned(),
            application_index: None,
        }]
    );
}

#[test]
fn selector_skips_legacy_top_level_react_assertion() {
    let mut config = NoMistakesConfig {
        assert_no_fetch: Some(true),
        ..Default::default()
    };
    RuleSelection::parse(&[], &["assert-no-fetch".to_owned()])
        .unwrap()
        .apply_to_config(Path::new("."), &mut config, &[]);
    assert_eq!(config.assert_no_fetch, Some(false));
    assert_eq!(config.skipped_rules[0].rule, "assert-no-fetch");
}
