//! Required fields make an omitted rule family a compile error in the facade.

use super::host::GraphRuleRequest;
use super::tsconfig_gate_coverage::TsconfigGateHooks;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;
use std::sync::OnceLock;
mod actions;
mod dynamodb;
pub mod graph_policy;
mod ops_inline;
mod postgres;
mod quality;
mod testing;
mod web;
pub use actions::*;
pub use dynamodb::*;
pub use graph_policy::*;
pub use ops_inline::*;
pub use postgres::*;
pub use quality::*;
pub use testing::*;
pub use web::*;

/// A rule that reads the prepared dependency graph.
pub struct GraphRule {
    pub validate: fn(&RuleDef) -> Result<BTreeSet<String>>,
    pub check: fn(&GraphRuleRequest<'_>, Option<&AnalysisSession>) -> Result<AnalysisDiagnostics>,
}

pub struct RuleSet {
    pub actions: &'static ActionsRules,
    pub dynamodb: &'static DynamodbRules,
    pub graph_policy: &'static GraphPolicyRules,
    pub ops_inline: &'static OpsInlineRules,
    pub postgres: &'static PostgresRules,
    pub quality: &'static QualityRules,
    pub testing: &'static TestingRules,
    pub web: &'static WebRules,
    pub tsconfig_gate_coverage: &'static dyn TsconfigGateHooks,
    pub queue_no_enqueue_in_transaction: GraphRule,
    pub queue_rate_limit_error_delay: GraphRule,
}

static RULES: OnceLock<&'static RuleSet> = OnceLock::new();
#[cfg(feature = "test-support")]
static POSTGRES_TEST_OVERRIDE: OnceLock<&'static PostgresRules> = OnceLock::new();

#[cfg(feature = "test-support")]
static GRAPH_POLICY_TEST_OVERRIDE: OnceLock<&'static GraphPolicyRules> = OnceLock::new();
#[cfg(feature = "test-support")]
static OPS_INLINE_TEST_OVERRIDE: OnceLock<&'static OpsInlineRules> = OnceLock::new();
#[cfg(feature = "test-support")]
static QUALITY_TEST_OVERRIDE: OnceLock<&'static QualityRules> = OnceLock::new();
#[cfg(feature = "test-support")]
static WEB_TEST_OVERRIDE: OnceLock<&'static WebRules> = OnceLock::new();

pub fn install(rules: &'static RuleSet) {
    RULES.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
pub fn install_web_for_tests(rules: &'static WebRules) {
    WEB_TEST_OVERRIDE.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
#[doc(hidden)]
pub fn install_postgres_for_test(rules: &'static PostgresRules) {
    POSTGRES_TEST_OVERRIDE.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
pub fn install_graph_policy_for_tests(rules: &'static GraphPolicyRules) {
    GRAPH_POLICY_TEST_OVERRIDE.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
pub fn install_ops_inline_for_tests(rules: &'static OpsInlineRules) {
    OPS_INLINE_TEST_OVERRIDE.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
pub fn install_quality_for_tests(rules: &'static QualityRules) {
    QUALITY_TEST_OVERRIDE.get_or_init(|| rules);
}

pub(crate) fn installed() -> &'static RuleSet {
    RULES
        .get()
        .expect("no rule set is installed: depend on no-mistakes instead of no-mistakes-core")
}

pub(crate) fn actions() -> &'static ActionsRules {
    installed().actions
}

pub(crate) fn dynamodb() -> &'static DynamodbRules {
    installed().dynamodb
}

pub(crate) fn postgres() -> &'static PostgresRules {
    if let Some(rules) = RULES.get() {
        return rules.postgres;
    }
    #[cfg(feature = "test-support")]
    if let Some(rules) = POSTGRES_TEST_OVERRIDE.get() {
        return rules;
    }
    &super::postgres_hooks::CORE_RULES
}

pub(crate) fn quality() -> &'static QualityRules {
    if let Some(rules) = RULES.get() {
        return rules.quality;
    }
    #[cfg(feature = "test-support")]
    if let Some(rules) = QUALITY_TEST_OVERRIDE.get() {
        return rules;
    }
    installed().quality
}

pub(crate) fn testing() -> &'static TestingRules {
    installed().testing
}

pub(crate) fn graph_policy() -> &'static GraphPolicyRules {
    if let Some(rules) = RULES.get() {
        return rules.graph_policy;
    }
    #[cfg(feature = "test-support")]
    if let Some(rules) = GRAPH_POLICY_TEST_OVERRIDE.get() {
        return rules;
    }
    &graph_policy::CORE_FALLBACK
}

pub(crate) fn ops_inline() -> &'static OpsInlineRules {
    if let Some(rules) = RULES.get() {
        return rules.ops_inline;
    }
    #[cfg(feature = "test-support")]
    if let Some(rules) = OPS_INLINE_TEST_OVERRIDE.get() {
        return rules;
    }
    &ops_inline::CORE_FALLBACK
}

pub(crate) fn web() -> &'static WebRules {
    if let Some(rules) = RULES.get() {
        return rules.web;
    }
    #[cfg(feature = "test-support")]
    if let Some(rules) = WEB_TEST_OVERRIDE.get() {
        return rules;
    }
    &web::CORE_FALLBACK
}

/// Dispatch through the installed adapter with the caller's prepared sources.
macro_rules! action_diagnostics {
    ($field:ident) => {
        pub fn diagnostics_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            use crate::codebase::rules::{github_actions_host::NoMistakesActionsHost, rule_set};
            let host = NoMistakesActionsHost::new(root, config, sources);
            (rule_set::actions().$field.diagnostics)(&host, files, defer_suppression)
        }
    };
}
pub(crate) use action_diagnostics;
