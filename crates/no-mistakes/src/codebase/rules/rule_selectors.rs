pub use super::rule_groups::{
    rule_group, rule_requirements, rules_in_group, RuleGroup, RuleRequirement,
};
use super::rule_ids::configurable_rule_ids;
use crate::config::v2::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::rule_ids::closest_rule_id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RuleSelector {
    RuleId(String),
    Group(RuleGroup),
    Requires(RuleRequirement),
}

impl RuleSelector {
    pub fn parse(raw: &str) -> Result<Self> {
        if let Some(name) = raw.strip_prefix("group:") {
            return match RuleGroup::parse(name) {
                Some(group) => Ok(Self::Group(group)),
                None => bail!(
                    "unknown rule group `{name}` in selector `{raw}`; valid groups: {}",
                    valid_groups()
                ),
            };
        }
        if let Some(name) = raw.strip_prefix("requires:") {
            return match RuleRequirement::parse(name) {
                Some(requirement) => Ok(Self::Requires(requirement)),
                None => bail!(
                    "unknown rule requirement `{name}` in selector `{raw}`; supported requirements: {}",
                    supported_requirements()
                ),
            };
        }
        if configurable_rule_ids().any(|id| id == raw) {
            return Ok(Self::RuleId(raw.to_owned()));
        }
        let suggestion = closest_rule_id(raw, configurable_rule_ids())
            .map(|candidate| format!(" Did you mean `{candidate}`?"))
            .unwrap_or_default();
        bail!(
            "unknown rule selector `{raw}`.{suggestion} Expected a registered rule ID, `group:<name>` (valid groups: {}), or `requires:<requirement>` (supported requirements: {}).",
            valid_groups(),
            supported_requirements()
        )
    }

    pub fn matches(&self, rule_id: &str) -> bool {
        match self {
            Self::RuleId(id) => id == rule_id,
            Self::Group(group) => rule_group(rule_id) == Some(*group),
            Self::Requires(requirement) => rule_requirements(rule_id).contains(requirement),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::RuleId(id) => id.clone(),
            Self::Group(group) => format!("group:{}", group.as_str()),
            Self::Requires(requirement) => format!("requires:{}", requirement.as_str()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkippedRuleReason {
    MatchedSkip,
    ExcludedByOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRule {
    pub rule: String,
    pub reason: SkippedRuleReason,
    pub selector: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleSelection {
    only: Vec<RuleSelector>,
    skip: Vec<RuleSelector>,
}

impl RuleSelection {
    pub fn parse(only: &[String], skip: &[String]) -> Result<Self> {
        Ok(Self {
            only: parse_unique(only)?,
            skip: parse_unique(skip)?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.only.is_empty() && self.skip.is_empty()
    }

    pub fn has_only(&self) -> bool {
        !self.only.is_empty()
    }

    pub fn skip_decision(&self, rule_id: &str) -> Option<(SkippedRuleReason, String)> {
        if let Some(selector) = self.skip.iter().find(|selector| selector.matches(rule_id)) {
            return Some((SkippedRuleReason::MatchedSkip, selector.label()));
        }
        if !self.only.is_empty() && !self.only.iter().any(|selector| selector.matches(rule_id)) {
            let selector = self
                .only
                .iter()
                .map(RuleSelector::label)
                .collect::<Vec<_>>()
                .join(", ");
            return Some((SkippedRuleReason::ExcludedByOnly, selector));
        }
        None
    }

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
        let mut skipped: BTreeMap<String, (SkippedRuleReason, String)> = BTreeMap::new();
        for (rule, is_active) in config.rules.iter_mut().zip(active) {
            if !is_active {
                continue;
            }
            if let Some((reason, selector)) = self.skip_decision(&rule.rule) {
                rule.enabled = false;
                skipped
                    .entry(rule.rule.clone())
                    .or_insert((reason, selector));
            }
        }
        config.skipped_rules = skipped
            .into_iter()
            .map(|(rule, (reason, selector))| SkippedRule {
                rule,
                reason,
                selector,
            })
            .collect();
    }
}

fn parse_unique(raw: &[String]) -> Result<Vec<RuleSelector>> {
    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let parsed = RuleSelector::parse(item)?;
        if !out.contains(&parsed) {
            out.push(parsed);
        }
    }
    Ok(out)
}

fn valid_groups() -> String {
    RuleGroup::ALL
        .iter()
        .map(|group| group.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn supported_requirements() -> String {
    RuleRequirement::ALL
        .iter()
        .map(|requirement| requirement.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "rule_selectors_tests.rs"]
mod tests;
