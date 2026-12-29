use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Where one rule application is declared: its config file and its position
/// among the enabled applications of that rule in the file.
#[derive(Clone, Debug)]
pub struct ApplicationOrigin {
    pub file: PathBuf,
    pub ordinal: usize,
    pub name: Option<String>,
    /// False for an enabled row with no effective target: it is not in
    /// `rule_applications`, but it still holds a position and a base match.
    pub targeted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkippedRuleReason {
    MatchedSkip,
    ExcludedByOnly,
    RequiresFullCheck,
    OutsideFileSelection,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRule {
    pub rule: String,
    pub reason: SkippedRuleReason,
    pub selector: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_index: Option<usize>,
}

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
