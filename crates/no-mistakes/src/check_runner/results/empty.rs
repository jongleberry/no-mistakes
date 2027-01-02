use super::CheckResults;
use crate::check_tasks::CheckTask;
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::unique_exports::PreparedUniqueExportFinding;
use no_mistakes::integration_tests::IntegrationFinding;
use no_mistakes::queue::CheckFinding;
use no_mistakes::react_traits;
use std::time::Duration;

pub struct CompletedDomainChecks {
    pub react: CheckTask<Vec<react_traits::Violation>>,
    pub queues: CheckTask<Vec<CheckFinding>>,
    pub rules: CheckTask<Vec<RuleFinding>>,
    pub integration: CheckTask<Vec<IntegrationFinding>>,
    pub codebase: CheckTask<Vec<PreparedUniqueExportFinding>>,
    pub filesystem_rules: CheckTask<Vec<RuleFinding>>,
}

pub(super) fn timings(d: [Duration; 8]) -> Vec<(&'static str, Duration)> {
    const NAMES: [&str; 8] = [
        "discover",
        "parse_extract",
        "react",
        "queues",
        "rules",
        "integration",
        "codebase",
        "filesystem_rules",
    ];
    NAMES.into_iter().zip(d).collect()
}

pub fn empty_results(warnings: [Option<String>; 1]) -> CheckResults {
    let warnings = warnings.into_iter().flatten().collect();
    CheckResults {
        partial: false,
        baseline_ratchet: None,
        baseline_sites: Vec::new(),
        incomplete_unused_directive_paths: Default::default(),
        incomplete: Vec::new(),
        react: Vec::new(),
        queues: Vec::new(),
        rules: Vec::new(),
        integration: Vec::new(),
        runner_config_deadlines: None,
        codebase: Vec::new(),
        warnings,
        analysis_warning_count: 0,
        analysis_fallbacks: Vec::new(),
        advisories: Vec::new(),
        query_gaps: Default::default(),
        origins: Default::default(),
        template_hints: Default::default(),
        unprefixed_advisories: Default::default(),
        postgres_lock_inventory_configured_once: false,
        sql_verdicts: Vec::new(),
        sql_skipped_statements: Default::default(),
        include_sql_verdicts: false,
        suppressed: Vec::new(),
        include_suppressed: false,
        unproven_member_query_sql: 0,
        unproven_member_query_sites: Vec::new(),
        accepted_bounds: Vec::new(),
        skipped_rules: Vec::new(),
        timings: timings([Duration::ZERO; 8]),
    }
}

impl CheckResults {
    pub fn empty_with_config(config: &no_mistakes::config::v2::NoMistakesConfig) -> Self {
        let mut empty = crate::check_runner::empty_results([None]);
        empty.partial = !config.partial_files.is_empty();
        empty.warnings.clone_from(&config.analysis_warnings);
        empty.analysis_warning_count = empty.warnings.len();
        empty
            .analysis_fallbacks
            .clone_from(&config.analysis_fallbacks);
        empty.postgres_lock_inventory_configured_once = config
            .rule_applications(no_mistakes::codebase::rules::POSTGRES_LOCK_INVENTORY)
            .len()
            == 1;
        empty.skipped_rules.clone_from(&config.skipped_rules);
        empty
    }
}
