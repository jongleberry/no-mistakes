use super::{schema::RuleDef, NoMistakesConfig};
use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
mod legacy;
pub(super) use legacy::validate_inventory_policy;
pub(crate) use legacy::validate_low_alias;
use legacy::{default_unanalyzable, legacy_policy};
pub(super) use legacy::{legacy_sql_options, project_sql_policy, sql_policy_rule};
mod fallback;
pub use fallback::AnalysisFallback;
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    Serialize,
    ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    #[default]
    Max,
}
pub use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

/// Resolved before fact demand. Non-adopters retain maximum analysis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectiveRuleAnalysis {
    pub effort: Effort,
    pub unanalyzable: Unanalyzable,
}

impl RuleDef {
    pub(super) fn configured_effort(&self) -> Result<Option<Effort>> {
        self.options
            .get("effort")
            .filter(|value| !value.is_null() && value.as_str() != Some(""))
            .map(|value| {
                Effort::deserialize(value).with_context(|| {
                    let allowed = Effort::value_variants()
                        .iter()
                        .filter_map(Effort::to_possible_value)
                        .map(|value| value.get_name().to_owned())
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!(
                        "{}: invalid options.effort (expected one of: {allowed})",
                        self.rule
                    )
                })
            })
            .transpose()
    }
}

impl NoMistakesConfig {
    pub fn requested_rule_analysis(&self, rule: &RuleDef) -> Result<EffectiveRuleAnalysis> {
        validate_inventory_policy(rule)?;
        let effort = self
            .effort_override
            .or(rule.configured_effort()?)
            .or(self.effort)
            .unwrap_or_default();
        if rule.options.get("unanalyzable").is_some()
            && (!legacy_sql_options(&rule.rule) || sql_policy_rule(&rule.rule))
        {
            validate_low_alias(rule)?;
        }
        let mut unanalyzable = if rule.rule == "postgres-lock-inventory" {
            Unanalyzable::Report
        } else if let Some(shared) = option(rule, "unanalyzable")? {
            shared
        } else if matches!(
            rule.rule.as_str(),
            "github-actions-env-policy" | "github-actions-no-insta-snapshot-updates"
        ) {
            self.unanalyzable.unwrap_or(Unanalyzable::Advise)
        } else {
            legacy_policy(rule)?
                .or(self.unanalyzable)
                .or(self.unanalyzable_sql)
                .unwrap_or_else(|| default_unanalyzable(&rule.rule))
        };
        if rule.rule == "postgres-grouping-not-aggregation"
            && matches!(unanalyzable, Unanalyzable::Report | Unanalyzable::Error)
        {
            unanalyzable = Unanalyzable::Advise;
        }
        Ok(EffectiveRuleAnalysis {
            effort,
            unanalyzable,
        })
    }

    #[doc(hidden)]
    pub fn delegate_sql_gaps_to_baseline(&mut self) -> Result<()> {
        for rule in self.rules.iter_mut().filter(|rule| {
            rule.enabled
                && (sql_policy_rule(&rule.rule)
                    || crate::codebase::rules::postgres_unanalyzable_schema::RULE_IDS
                        .contains(&rule.rule.as_str()))
        }) {
            if sql_policy_rule(&rule.rule) && (rule.options.is_null() || rule.options.is_mapping())
            {
                validate_low_alias(rule)?;
                if matches!(
                    rule.rule.as_str(),
                    "postgres-lock-written-rows-only"
                        | "postgres-lock-reason"
                        | "postgres-sql-shape-policy"
                        | "postgres-no-generated-column-writes"
                ) {
                    rule.delegate_sql_gaps = true;
                    continue;
                }
                rule.options["unanalyzableSql"] = "ignore".into();
            }
            if let Some(policy) = &mut rule.resolved_analysis {
                policy.unanalyzable = Unanalyzable::Ignore;
            }
        }
        Ok(())
    }

    /// Read the post-validation policy used by both planning and rule execution.
    pub fn effective_rule_analysis(&self, rule: &RuleDef) -> Result<EffectiveRuleAnalysis> {
        if let Some(resolved) = rule.resolved_analysis {
            return Ok(resolved);
        }
        let mut policy = self.requested_rule_analysis(rule)?;
        policy.effort = Effort::Max;
        Ok(policy)
    }

    /// Propagate shared defaults and normalize advisory-only SQL policy aliases
    /// without inserting options for implicit defaults.
    pub fn materialize_analysis_defaults(&mut self) -> Result<()> {
        for index in 0..self.rules.len() {
            let rule = &self.rules[index];
            if !rule.enabled {
                rule.configured_effort()?;
                continue;
            }
            // Preserve the rule parser's original invalid-type diagnostic.
            if !rule.options.is_null() && !rule.options.is_mapping() {
                continue;
            }
            let policy = self.requested_rule_analysis(rule)?;
            let shared: Option<Unanalyzable> = option(rule, "unanalyzable")?;
            let has_alias = rule.options.get("unanalyzableSql").is_some();
            let inherited = self.unanalyzable.or(self.unanalyzable_sql);
            let alias = rule
                .options
                .get("unanalyzableSql")
                .and_then(serde_yaml::Value::as_str);
            let normalize_alias = alias.is_some_and(|value| {
                value.trim().eq_ignore_ascii_case("error")
                    || (rule.rule == "postgres-grouping-not-aggregation"
                        && ["fail", "report"]
                            .iter()
                            .any(|mode| value.trim().eq_ignore_ascii_case(mode)))
            });
            if (shared.is_some() || (!has_alias && inherited.is_some()) || normalize_alias)
                && sql_policy_rule(&rule.rule)
            {
                let value = canonical_sql_policy(&rule.rule, policy.unanalyzable);
                if self.rules[index].options.is_null() {
                    self.rules[index].options = serde_yaml::Value::Mapping(Default::default());
                }
                if policy.unanalyzable == Unanalyzable::Error && shared.is_none() {
                    self.rules[index].options["unanalyzable"] = "error".into();
                }
                self.rules[index].options["unanalyzableSql"] = value.into();
            }
        }
        Ok(())
    }
}

pub(super) fn canonical_sql_policy(rule: &str, policy: Unanalyzable) -> &'static str {
    match policy {
        Unanalyzable::Report | Unanalyzable::Error
            if rule == "postgres-grouping-not-aggregation" =>
        {
            "advise"
        }
        Unanalyzable::Report | Unanalyzable::Error
            if rule == "postgres-require-query-annotation" =>
        {
            "report"
        }
        Unanalyzable::Report | Unanalyzable::Error => "fail",
        Unanalyzable::Advise => "advise",
        Unanalyzable::Ignore => "ignore",
    }
}

fn option<T: serde::de::DeserializeOwned>(rule: &RuleDef, key: &str) -> Result<Option<T>> {
    rule.options
        .get(key)
        .map(|value| {
            serde_yaml::from_value(value.clone())
                .with_context(|| format!("{}: invalid options.{key}", rule.rule))
        })
        .transpose()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
