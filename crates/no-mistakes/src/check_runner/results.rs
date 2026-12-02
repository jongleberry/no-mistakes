use crate::check_parallel::DomainResults;
use anyhow::Result;
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::config::v2::DisableDirectivePolicy;
use std::time::Duration;
mod advisories;
mod partial;
pub use partial::retain_domain_checks;
mod empty;
pub use empty::{empty_results, CompletedDomainChecks};
mod render;
pub use render::json_value;
mod model;
pub use model::CheckResults;
mod ratchet;
pub mod suppression;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod suppression_tests;
mod warnings;
use no_mistakes::codebase::rules::SuppressedFinding;

pub struct FinalizeInput<'a> {
    pub root: &'a std::path::Path,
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
    pub completed: CompletedDomainChecks,
    pub include_suppressed: bool,
    pub unproven_member_query_sql: u32,
    pub sql_verdicts: Vec<no_mistakes::codebase::postgres::SqlObligationVerdict>,
    pub include_sql_verdicts: bool,
}

pub fn finalize_domain_checks(input: FinalizeInput<'_>) -> Result<CheckResults> {
    let FinalizeInput {
        root,
        facts,
        runner_config_deadlines,
        config,
        filesystem_files,
        disable_directives,
        sources,
        filesystem_rules_enabled,
        react_warning,
        discover_duration,
        facts_duration,
        mut completed,
        include_suppressed,
        unproven_member_query_sql,
        sql_verdicts,
        include_sql_verdicts,
    } = input;
    let pre_suppressed = suppression::take_pre_suppressed(&mut completed);
    let warnings::CollectedWarnings {
        warnings,
        analysis_warning_count,
    } = warnings::collect(root, facts, config, react_warning, &mut completed);
    let CompletedDomainChecks {
        mut react,
        mut queues,
        mut rules,
        mut integration,
        mut codebase,
        mut filesystem_rules,
    } = completed;
    let react_suppression_targets = react.react_suppression_targets.as_slice();
    let rule_suppression_sources = rules.suppression_sources.as_slice();
    let audit_directives = config.audits_disable_directives();
    let retain_suppression =
        include_suppressed || audit_directives || config.baseline_ratchet.is_some();
    let mut advisories = advisories::collect(
        filesystem_rules_enabled,
        retain_suppression,
        root,
        config,
        filesystem_files,
        sources,
    )?;
    let mut advisory_sql =
        no_mistakes::check_ratchet::advisories::SqlFingerprints::for_rule_findings(
            root,
            facts,
            config,
            rules.findings.iter().chain(&filesystem_rules.findings),
        );
    advisories::merge_sql(
        &mut advisories,
        root,
        sources,
        facts,
        &sql_verdicts,
        config.baseline_ratchet.as_ref().map(|_| &mut advisory_sql),
    );
    advisories.extend(std::mem::take(&mut rules.advisories));
    advisories.extend(std::mem::take(&mut filesystem_rules.advisories));
    let accounting = suppression::apply_if_requested(
        retain_suppression,
        suppression::Inputs {
            pre_suppressed,
            root,
            sources,
            react: &mut react.findings,
            react_suppression_targets: retain_suppression.then_some(react_suppression_targets),
            queues: &mut queues.findings,
            rules: &mut rules.findings,
            rule_suppression_sources,
            filesystem: &mut filesystem_rules.findings,
            integration: &mut integration.findings,
            codebase: &mut codebase.findings,
            advisories: &mut advisories,
        },
    );
    let directive_findings = disable_directives.findings_with_postgres(
        config,
        filesystem_files,
        sources,
        facts,
        &accounting.consumed,
    )?;

    if config.report_unused_disable_directives == DisableDirectivePolicy::Report {
        rules.findings.extend(directive_findings);
    } else {
        advisories.extend(directive_findings);
    }
    // The public `rules` list has historically contained both codebase and
    // filesystem findings in that domain order. Preserve it while retaining
    // the distinct adapter identity in optional suppression accounting.
    rules.findings.extend(filesystem_rules.findings);
    advisories::demote(
        config,
        &mut queues.findings,
        &mut rules.findings,
        &mut codebase.findings,
        &mut advisories,
    );
    no_mistakes::codebase::rules::lint_rule_enforcement::coalesce(&mut rules.findings);
    let codebase_findings = codebase.findings.into_iter().map(|p| p.finding).collect();
    let (baseline_sites, incomplete) =
        config
            .baseline_ratchet
            .as_ref()
            .map_or_else(Default::default, |_| {
                let sites = ratchet::sites(
                    root,
                    sources,
                    facts,
                    config,
                    &advisories,
                    &accounting.suppressed,
                    &mut advisory_sql,
                );
                let failures = (no_mistakes::codebase::postgres_analysis::hooks()
                    .ratchet_input_failures)(facts);
                (sites, failures)
            });
    let suppressed = accounting.into_public(include_suppressed);
    Ok(CheckResults {
        baseline_ratchet: None,
        baseline_sites,
        incomplete,
        timings: empty::timings([
            discover_duration,
            facts_duration,
            react.duration,
            queues.duration,
            rules.duration,
            integration.duration,
            codebase.duration,
            filesystem_rules.duration,
        ]),
        react: react.findings,
        queues: queues.findings,
        rules: rules.findings,
        integration: integration.findings,
        runner_config_deadlines,
        codebase: codebase_findings,
        warnings,
        analysis_warning_count,
        analysis_fallbacks: config.analysis_fallbacks.clone(),
        advisories,
        sql_verdicts,
        sql_skipped_statements: facts.sql_skipped_statements(),
        include_sql_verdicts,
        suppressed,
        include_suppressed,
        unproven_member_query_sql,
        unproven_member_query_sites: facts.unproven_member_query_sites(root),
        accepted_bounds: facts.accepted_statement_bounds(),
        skipped_rules: config.skipped_rules.clone(),
    })
}
