use super::analysis_policy::EffectiveRuleAnalysis;
use serde::{Deserialize, Serialize};

mod applications;
pub mod entry_message;
#[doc(hidden)]
pub mod postgres_executors;
mod postgres_polymorphic_target;
mod raw_id;
mod runner_projects;
#[doc(hidden)]
pub mod strict_rule_options;
mod string_or_list;
mod types;
#[doc(hidden)]
pub mod unused_allow_policies;

pub use postgres_polymorphic_target::{
    PostgresPolymorphicTargetAllowEntry, PostgresPolymorphicTargetOptions,
};
pub use raw_id::RawRuleId;
pub use runner_projects::OpaqueRunnerProjects;
pub use strict_rule_options::invalid_option;
pub use string_or_list::StringOrList;
pub use types::{
    ApplicationOrigin, DisableDirectivePolicy, RuleScope, RuleSeverity, RuleTestTargets,
    SkippedRule, SkippedRuleReason,
};
pub use unused_allow_policies::UnusedAllowPolicies;

/// A configured rule application.
///
/// Unlike ESLint-style rule maps, no-mistakes rules are reusable applications:
/// the same `rule` can be attached to different projects or test groups with
/// different names and options.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", try_from = "RawRuleDef")]
pub struct RuleDef {
    #[serde(skip)]
    pub resolved_analysis: Option<EffectiveRuleAnalysis>,
    #[serde(skip)]
    pub resolved_application_index: Option<usize>,
    #[serde(skip)]
    #[doc(hidden)]
    pub selector_skipped: bool,
    #[serde(skip)]
    pub delegate_sql_gaps: bool,
    pub name: Option<String>,
    pub rule: String,
    pub message: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub projects: Vec<String>,
    pub tests: RuleTestTargets,
    pub scope: Option<RuleScope>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    #[serde(default = "empty_options")]
    pub options: serde_yaml::Value,
    /// `error` (default for most rules) fails `check`; `advisory` reports the
    /// findings as non-failing advisories.
    pub severity: RuleSeverity,
    /// Per-application override for `reportUnusedAllowEntries`; inherits the
    /// repository setting when omitted.
    pub report_unused_allow_entries: Option<DisableDirectivePolicy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawRuleDef {
    repository: Option<String>,
    name: Option<String>,
    rule: String,
    message: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
    projects: Vec<String>,
    tests: RuleTestTargets,
    scope: Option<RuleScope>,
    include: Vec<String>,
    exclude: Vec<String>,
    #[serde(default = "empty_options")]
    options: serde_yaml::Value,
    severity: Option<RuleSeverity>,
    report_unused_allow_entries: Option<DisableDirectivePolicy>,
}

impl Default for RawRuleDef {
    fn default() -> Self {
        Self {
            repository: None,
            name: None,
            rule: String::new(),
            message: None,
            enabled: true,
            projects: Vec::new(),
            tests: RuleTestTargets::default(),
            scope: None,
            include: Vec::new(),
            exclude: Vec::new(),
            options: empty_options(),
            severity: None,
            report_unused_allow_entries: None,
        }
    }
}

impl TryFrom<RawRuleDef> for RuleDef {
    type Error = &'static str;

    fn try_from(mut raw: RawRuleDef) -> Result<Self, Self::Error> {
        if let Some(id) = raw.repository {
            if !raw.rule.is_empty() || raw.scope.is_some() || id.trim().is_empty() {
                return Err("use a nonempty rule ID in `repository` without `rule` or `scope`");
            }
            raw.rule = id;
            raw.scope = Some(RuleScope::Repository);
        }
        let severity = raw
            .severity
            .unwrap_or_else(|| RuleSeverity::default_for_rule(&raw.rule));
        Ok(Self {
            resolved_analysis: None,
            resolved_application_index: None,
            selector_skipped: false,
            delegate_sql_gaps: false,
            name: raw.name,
            rule: raw.rule,
            message: raw.message,
            enabled: raw.enabled,
            projects: raw.projects,
            tests: raw.tests,
            scope: raw.scope,
            include: raw.include,
            exclude: raw.exclude,
            options: raw.options,
            severity,
            report_unused_allow_entries: raw.report_unused_allow_entries,
        })
    }
}

impl RuleDef {
    /// Canonical rule entry keys after expanding repository shorthand.
    pub const SUPPORTED_KEYS: &'static [&'static str] = &[
        "name",
        "rule",
        "message",
        "enabled",
        "projects",
        "tests",
        "scope",
        "include",
        "exclude",
        "options",
        "severity",
        "reportUnusedAllowEntries",
    ];
}

impl Default for RuleDef {
    fn default() -> Self {
        Self {
            resolved_analysis: None,
            resolved_application_index: None,
            selector_skipped: false,
            delegate_sql_gaps: false,
            name: None,
            rule: String::new(),
            message: None,
            enabled: true,
            projects: Vec::new(),
            tests: RuleTestTargets::default(),
            scope: None,
            include: Vec::new(),
            exclude: Vec::new(),
            options: empty_options(),
            severity: RuleSeverity::Error,
            report_unused_allow_entries: None,
        }
    }
}

fn default_true() -> bool {
    true
}

fn empty_options() -> serde_yaml::Value {
    serde_yaml::Value::Mapping(Default::default())
}
