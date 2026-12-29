use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DisableDirectivePolicy {
    #[default]
    Advise,
    Report,
    Ignore,
}

/// Staged-rollout severity of a rule application.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleSeverity {
    /// Findings fail the run (exit 1). This is the default.
    #[default]
    Error,
    /// Findings are still reported, but as non-failing advisories.
    Advisory,
}

impl RuleSeverity {
    pub fn default_for_rule(rule: &str) -> Self {
        if rule == "postgres-lock-reason" {
            Self::Advisory
        } else {
            Self::Error
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RuleTestTargets {
    pub dotnet: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bun: Vec<String>,
    pub vitest: Vec<String>,
    pub playwright: Vec<String>,
    pub swift: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum RuleScope {
    Repository,
}
