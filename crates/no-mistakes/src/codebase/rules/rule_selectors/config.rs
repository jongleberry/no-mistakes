use super::catalog::application_requires_schema_catalog;
use super::{RuleRequirement, RuleSelection, RuleSelector, SkippedRule};
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl RuleSelection {
    pub fn apply_to_config(&self, root: &Path, config: &mut NoMistakesConfig, files: &[PathBuf]) {
        if self.is_empty() {
            return;
        }
        config.only_rules_selected = self.has_only();
        self.configure_files(config);
        let decisions: Vec<_> = config
            .rules
            .iter()
            .map(|rule| {
                if !rule.enabled || !config.rule_has_effective_target(rule) {
                    return None;
                }
                Some(
                    self.skip_decision_for(|selector| match selector {
                        RuleSelector::Requires(RuleRequirement::SchemaCatalogPath) => {
                            application_requires_schema_catalog(root, config, rule, files)
                        }
                        _ => selector.matches(&rule.rule),
                    })
                    .or_else(|| self.file_decision(root, config, rule)),
                )
            })
            .collect();
        let mut indices = BTreeMap::new();
        let mut applications: BTreeMap<String, Vec<SkippedRule>> = BTreeMap::new();
        let mut retained = std::collections::BTreeSet::new();
        for (rule, decision) in config.rules.iter_mut().zip(decisions) {
            let index = indices.entry(rule.rule.clone()).or_insert(0);
            *index += 1;
            let Some(decision) = decision else { continue };
            if let Some((reason, selector)) = decision {
                rule.enabled = false;
                rule.selector_skipped = true;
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
        if self.react_skip().is_some() {
            // An entry without a target was not decided above.
            for rule in config
                .rules
                .iter_mut()
                .filter(|rule| rule.rule == react_rule)
            {
                rule.selector_skipped |= rule.enabled;
                rule.enabled = false;
            }
        }
        if crate::react_traits::prepare_check_from_loaded_config(config, false).enabled() {
            if let Some((reason, selector)) = self.react_skip() {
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
