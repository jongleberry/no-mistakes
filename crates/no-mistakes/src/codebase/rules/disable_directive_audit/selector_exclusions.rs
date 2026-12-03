use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct SelectorExclusions<'a> {
    pub(super) omits_integration: bool,
    pub(super) rules: BTreeSet<&'a str>,
    pub(super) applications: BTreeMap<&'a str, BTreeSet<usize>>,
}

impl<'a> SelectorExclusions<'a> {
    pub(super) fn from_config(config: &'a NoMistakesConfig) -> Self {
        let mut exclusions = Self {
            omits_integration: config.only_rules_selected,
            ..Self::default()
        };
        if config.only_rules_selected {
            exclusions.rules.insert("queues-check");
        }
        if config.skipped_rules.is_empty() {
            return exclusions;
        }
        let retained: BTreeSet<_> = config
            .rules
            .iter()
            .filter(|rule| rule.enabled && config.rule_has_effective_target(rule))
            .map(|rule| rule.rule.as_str())
            .collect();
        for entry in &config.skipped_rules {
            if !retained.contains(entry.rule.as_str()) {
                exclusions.rules.insert(entry.rule.as_str());
            } else {
                exclusions
                    .applications
                    .entry(entry.rule.as_str())
                    .or_default()
                    .extend(entry.application_index);
            }
        }
        exclusions
    }
}
