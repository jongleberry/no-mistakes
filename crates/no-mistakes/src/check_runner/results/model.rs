use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::unique_exports::UniqueExportFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;
use std::time::Duration;

mod messages;

pub struct FinalizeInput<'a> {
    pub root: &'a std::path::Path,
    pub graph_plan: Option<no_mistakes::codebase::dependencies::graph::GraphBuildPlan>,
    pub facts: &'a no_mistakes::codebase::check_facts::CheckFactMap,
    pub runner_config_deadlines:
        Option<Vec<no_mistakes::integration_tests::RunnerConfigDeadlineEvidence>>,
    pub config: &'a no_mistakes::config::v2::NoMistakesConfig,
    pub disable_directives:
        &'a no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives,
    pub filesystem_files: &'a [std::path::PathBuf],
    pub sources: &'a no_mistakes::codebase::ts_source::SourceStore,
    pub filesystem_rules_enabled: bool,
    pub react_warning: Option<String>,
    pub discover_duration: Duration,
    pub facts_duration: Duration,
    pub completed: super::CompletedDomainChecks,
    pub include_suppressed: bool,
    pub unproven_member_query_sql: u32,
    pub sql_verdicts: Vec<no_mistakes::codebase::postgres::SqlObligationVerdict>,
    pub include_sql_verdicts: bool,
    pub session: &'a no_mistakes::codebase::analysis_session::AnalysisSession,
}

pub struct CheckResults {
    pub partial: bool,
    pub baseline_ratchet: Option<no_mistakes::check_ratchet::BaselineReport>,
    pub(super) baseline_sites: Vec<no_mistakes::check_ratchet::BaselineSite>,
    pub(super) incomplete_unused_directive_paths: std::collections::BTreeSet<std::path::PathBuf>,
    pub incomplete: Vec<no_mistakes::codebase::check_outcome::CheckFailure>,
    pub react: Vec<react_traits::Violation>,
    pub queues: Vec<CheckFinding>,
    pub rules: Vec<RuleFinding>,
    pub integration: Vec<IntegrationFinding>,
    pub runner_config_deadlines:
        Option<Vec<no_mistakes::integration_tests::RunnerConfigDeadlineEvidence>>,
    pub codebase: Vec<UniqueExportFinding>,
    pub warnings: Vec<String>,
    pub analysis_warning_count: usize,
    pub analysis_fallbacks: Vec<no_mistakes::config::v2::AnalysisFallback>,
    pub advisories: Vec<RuleFinding>,
    pub(crate) query_gaps: Vec<crate::codebase::check_facts::QueryGap>,
    pub(super) template_hints: std::collections::BTreeSet<(String, String, usize)>,
    pub(super) unprefixed_advisories: std::collections::BTreeSet<(String, String, usize, String)>,
    pub postgres_lock_inventory_configured_once: bool,
    pub sql_verdicts: Vec<no_mistakes::codebase::postgres::SqlObligationVerdict>,
    pub sql_skipped_statements: std::collections::BTreeMap<String, usize>,
    pub include_sql_verdicts: bool,
    pub(super) origins: super::suppression::Origins,
    pub suppressed: Vec<no_mistakes::codebase::rules::SuppressedFinding>,
    pub include_suppressed: bool,
    pub timings: Vec<(&'static str, Duration)>,
    pub unproven_member_query_sql: u32,
    pub unproven_member_query_sites:
        Vec<no_mistakes::codebase::postgres_analysis::UnprovenMemberQuerySite>,
    pub accepted_bounds: Vec<no_mistakes::codebase::check_facts::AcceptedStatementBound>,
    pub skipped_rules: Vec<no_mistakes::codebase::rules::rule_selectors::SkippedRule>,
}

impl CheckResults {
    pub fn has_blocking_incomplete(&self) -> bool {
        self.incomplete.iter().any(|failure| failure.is_blocking())
    }
}
