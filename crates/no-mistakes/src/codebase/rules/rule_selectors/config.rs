use super::catalog::application_requires_schema_catalog;
use super::{RuleRequirement, RuleSelection, RuleSelector, SkippedRule};
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;

impl RuleSelection {
    pub fn apply_to_config(&self, config: &mut NoMistakesConfig) {
        if self.is_empty() {
            return;
        }
        config.only_rules_selected = self.has_only();
        let active: Vec<bool> = config
            .rules
            .iter()
            .map(|rule| rule.enabled && config.rule_has_effective_target(rule))
            .collect();
        let mut indices = BTreeMap::new();
        let mut applications: BTreeMap<String, Vec<SkippedRule>> = BTreeMap::new();
        let mut retained = std::collections::BTreeSet::new();
        for (rule, is_active) in config.rules.iter_mut().zip(active) {
            let index = indices.entry(rule.rule.clone()).or_insert(0);
            *index += 1;
            if !is_active {
                continue;
            }
            let decision = self.skip_decision_for(|selector| match selector {
                RuleSelector::Requires(RuleRequirement::SchemaCatalogPath) => {
                    application_requires_schema_catalog(rule)
                }
                _ => selector.matches(&rule.rule),
            });
            if let Some((reason, selector)) = decision {
                rule.enabled = false;
                applications
                    .entry(rule.rule.clone())
                    .or_default()
                    .push(SkippedRule {
                        rule: rule.rule.clone(),
                        reason,
                        selector,
                        application_index: Some(*index),
                    });
            } else {
                retained.insert(rule.rule.clone());
            }
        }
        let react_rule = "assert-no-fetch";
        if crate::react_traits::prepare_check_from_loaded_config(config, false).enabled() {
            if let Some((reason, selector)) = self.skip_decision(react_rule) {
                config.assert_no_fetch = Some(false);
                if let Some(react) = &mut config.react_traits {
                    react.assert_no_fetch = Some(false);
                }
                applications
                    .entry(react_rule.to_owned())
                    .or_insert_with(|| {
                        vec![SkippedRule {
                            rule: react_rule.to_owned(),
                            reason,
                            selector,
                            application_index: None,
                        }]
                    });
            }
        }
        config.skipped_rules = applications
            .into_iter()
            .flat_map(|(rule, mut skipped)| {
                if !retained.contains(&rule)
                    && skipped.iter().all(|entry| {
                        entry.reason == skipped[0].reason && entry.selector == skipped[0].selector
                    })
                {
                    skipped.truncate(1);
                    skipped[0].application_index = None;
                }
                skipped
            })
            .collect();
    }
}
