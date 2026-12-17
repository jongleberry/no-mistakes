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

impl DisableDirectivePolicy {
    /// Rules whose stale-exception reporting predates the shared
    /// `reportUnusedAllowEntries` rollout. Those rules already failed `check`
    /// on a stale allowance, so their `unused-allow-entry` findings stay
    /// failing unless the configuration explicitly opts out; rules that only
    /// gained exception auditing through the shared mechanism default to
    /// `Advise` like the rest of the staged rollout.
    pub fn default_unused_allow_entries_for(rule: &str, option: &str) -> Self {
        if LEGACY_REPORT_UNUSED_ALLOW_RULES.contains(&rule)
            && !LEGACY_MAIN_ADVISORY_ALLOW_SITES.contains(&(rule, option))
        {
            Self::Report
        } else {
            Self::Advise
        }
    }

    /// Rule-granular counterpart for call sites that cannot know the option,
    /// such as the demote-time fallback for unrecorded findings. A rule with
    /// any legacy failing site keeps `Report`; the audit-site resolution in
    /// `default_unused_allow_entries_for` is exact and preferred.
    pub fn default_unused_allow_entries_for_rule(rule: &str) -> Self {
        if LEGACY_REPORT_UNUSED_ALLOW_RULES.contains(&rule) {
            Self::Report
        } else {
            Self::Advise
        }
    }
}

/// Rule ids that reported stale allowance or exemption entries as failing
/// findings before the shared `unused-allow-entry` audit existed. Migrating
/// them onto the shared audit must not weaken that ratchet.
const LEGACY_REPORT_UNUSED_ALLOW_RULES: &[&str] = &[
    "dependency-license-policy",
    "github-actions-job-timeouts",
    "github-actions-step-timeouts",
    "github-actions-test-timeout-literals",
    "markdown-eval-tests",
    "postgres-array-columns",
    "postgres-bounded-statements",
    "postgres-column-check-constraints",
    "postgres-column-naming",
    "postgres-column-requires-trigger",
    "postgres-duplicate-function-body",
    "postgres-finite-text-columns",
    "postgres-fk-index",
    "postgres-key-column-types",
    "postgres-no-add-column",
    "postgres-object-naming",
    "postgres-polymorphic-target",
    "postgres-redundant-index",
    "postgres-relational-storage",
    "postgres-required-comments",
    "postgres-required-predicates",
    "postgres-status-with-lifecycle-timestamps",
    "postgres-table-shape",
    "require-storybook-stories",
    "tsconfig-file-coverage",
    "tsconfig-gate-coverage",
];

/// Audit sites that already reported through the shared advisory
/// `AllowAudit` mechanism on main, inside rules whose other exception
/// options failed. These keep the staged-rollout `Advise` default: migrating
/// them must not turn advisory noise into a failing ratchet.
const LEGACY_MAIN_ADVISORY_ALLOW_SITES: &[(&str, &str)] = &[
    ("postgres-column-naming", "ignoreTablePatterns"),
    ("postgres-object-naming", "plural.ignorePatterns"),
    ("postgres-required-comments", "exemptColumnNamePatterns"),
];

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RuleTestTargets {
    pub dotnet: Vec<String>,
    pub vitest: Vec<String>,
    pub playwright: Vec<String>,
    pub swift: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum RuleScope {
    Repository,
}
