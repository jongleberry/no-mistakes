use super::rules::RuleDef;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

mod fallback;
#[doc(hidden)]
pub mod legacy;
pub use crate::file_diagnostics::Unanalyzable;
pub use fallback::AnalysisFallback;
pub use legacy::{
    canonical_sql_policy, default_unanalyzable, legacy_sql_options, project_sql_policy,
    sql_policy_rule, validate_inventory_policy, validate_low_alias,
};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize,
)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    #[default]
    Max,
}

/// Resolved before fact demand. Non-adopters retain maximum analysis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectiveRuleAnalysis {
    pub effort: Effort,
    pub unanalyzable: Unanalyzable,
}

impl RuleDef {
    pub fn configured_effort(&self) -> Result<Option<Effort>> {
        self.options
            .0
            .get("effort")
            .filter(|value| !value.is_null() && value.as_str() != Some(""))
            .map(|value| {
                Effort::deserialize(value).with_context(|| {
                    format!(
                        "{}: invalid options.effort (expected one of: low, max)",
                        self.rule
                    )
                })
            })
            .transpose()
    }
}

pub fn rule_option<T: serde::de::DeserializeOwned>(rule: &RuleDef, key: &str) -> Result<Option<T>> {
    rule.options
        .0
        .get(key)
        .map(|value| {
            serde_yaml::from_value(value.clone())
                .with_context(|| format!("{}: invalid options.{key}", rule.rule))
        })
        .transpose()
}
