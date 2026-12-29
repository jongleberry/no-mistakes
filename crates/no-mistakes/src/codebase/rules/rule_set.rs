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
mod postgres;
mod quality;
mod testing;
pub use actions::*;
pub use dynamodb::*;
pub use postgres::*;
pub use quality::*;
pub use testing::*;

/// A rule that reads the prepared dependency graph.
pub struct GraphRule {
    pub validate: fn(&RuleDef) -> Result<BTreeSet<String>>,
    pub check: fn(&GraphRuleRequest<'_>, Option<&AnalysisSession>) -> Result<AnalysisDiagnostics>,
}

pub struct RuleSet {
    pub actions: &'static ActionsRules,
    pub dynamodb: &'static DynamodbRules,
    pub postgres: &'static PostgresRules,
    pub quality: &'static QualityRules,
    pub testing: &'static TestingRules,
    pub tsconfig_gate_coverage: &'static dyn TsconfigGateHooks,
    pub queue_no_enqueue_in_transaction: GraphRule,
    pub queue_rate_limit_error_delay: GraphRule,
}

static RULES: OnceLock<&'static RuleSet> = OnceLock::new();
#[cfg(feature = "test-support")]
static POSTGRES_TEST_OVERRIDE: OnceLock<&'static PostgresRules> = OnceLock::new();

pub fn install(rules: &'static RuleSet) {
    RULES.get_or_init(|| rules);
}

#[cfg(feature = "test-support")]
#[doc(hidden)]
pub fn install_postgres_for_test(rules: &'static PostgresRules) {
    POSTGRES_TEST_OVERRIDE.get_or_init(|| rules);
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
    installed().quality
}

pub(crate) fn testing() -> &'static TestingRules {
    installed().testing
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
