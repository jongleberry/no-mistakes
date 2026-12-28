use super::{
    forbidden_calls, forbidden_dependencies, no_single_enqueue_in_loop, query_reached_per_item,
    queue_rate_limit_error_delay, required_entrypoint_reachability, rule_enabled,
    unconstructed_error_class, DepGraph, Path, Result, RuleFinding, FORBIDDEN_CALLS,
    FORBIDDEN_DEPENDENCIES, REQUIRED_ENTRYPOINT_REACHABILITY, UNCONSTRUCTED_ERROR_CLASS,
};
use crate::codebase::rules::entrypoint_effect_barrier;
use crate::codebase::rules::rule_set::CorrespondenceBaselines;
use crate::codebase::rules::test_correspondence;
use crate::codebase::rules::test_no_live_repository_scan::Resolution;

mod correspondence;
mod coverage;
mod cross_module;
mod entrypoint_barrier;
mod fragment_escape;
mod parallel;
mod part0;
mod part1;
mod part2;
mod postgres_explain_write;
mod postgres_held_client;
mod queue_transaction;
mod rate_limit_delay;
mod relative_imports;
mod request;

use crate::codebase::rules::postgres_held_client::project::ProjectedGraph;
use std::sync::OnceLock;

pub use request::GraphRuleRequest;

pub(crate) fn graph_rule_findings_with_session(
    request: GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let mut output = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut correspondence_baselines: Option<Box<dyn CorrespondenceBaselines>> = None;
    let mut audit_baselines = true;
    // Built by the first rule that needs it, then lent to the others.
    let projection = OnceLock::new();
    if let Some(partial) = session.filter(|session| session.partial_checks_enabled()) {
        let canonical_graph_failed = parallel::failed(partial, "codebase.canonical-graph");
        let production = "production-exports-only-used-by-tests";
        if rule_enabled(request.config, production)
            && (!canonical_graph_failed || partial.check_consumer_ready(production))
        {
            let config = request.config.scoped_for_rule_execution(production, None);
            collect_application(
                &GraphRuleRequest {
                    config: &config,
                    ..request
                },
                session,
                &mut correspondence_baselines,
                &mut output,
                &projection,
            )?;
        }
        let mut consumers = super::outcomes::GRAPH_CONSUMERS.iter().copied().peekable();
        while let Some(consumer) = consumers.next() {
            if consumer == production || !request.config.rule_execution_selects(consumer) {
                continue;
            }
            if canonical_graph_failed
                && consumer != crate::codebase::rules::POSTGRES_SQL_FRAGMENT_ESCAPE
                && !partial.check_consumer_ready(consumer)
            {
                continue;
            }
            if !canonical_graph_failed
                && parallel::eligible(&request, partial, consumer, consumers.peek().copied())
            {
                output.append(parallel::collect(&request, partial, &projection)?);
                consumers.next();
                continue;
            }
            for (index, application) in request
                .config
                .rule_applications(consumer)
                .into_iter()
                .enumerate()
            {
                let key =
                    crate::codebase::check_outcome::check_application_key(application, index + 1);
                if parallel::failed(partial, &key) {
                    audit_baselines &= consumer != test_correspondence::RULE_ID;
                    continue;
                }
                let config = request
                    .config
                    .scoped_for_rule_execution(consumer, Some(vec![index + 1]));
                collect_application(
                    &GraphRuleRequest {
                        config: &config,
                        ..request
                    },
                    session,
                    &mut correspondence_baselines,
                    &mut output,
                    &projection,
                )?;
            }
        }
    } else {
        collect_application(
            &request,
            session,
            &mut correspondence_baselines,
            &mut output,
            &projection,
        )?;
    }
    if audit_baselines {
        if let Some(baselines) = &mut correspondence_baselines {
            output
                .findings
                .extend(baselines.unused(&request.config.unused_allow_policies));
        }
    }
    Ok(output)
}

fn collect_application(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    correspondence_baselines: &mut Option<Box<dyn CorrespondenceBaselines>>,
    output: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
    projection: &OnceLock<ProjectedGraph>,
) -> Result<()> {
    let (findings, advisories) = (&mut output.findings, &mut output.advisories);
    cross_module::collect(request, session, findings, advisories)?;
    part0::collect(request, session, findings, advisories)?;
    part1::collect(
        request,
        session,
        findings,
        advisories,
        &mut output.suppressed,
    )?;
    part2::collect(
        request,
        session,
        findings,
        advisories,
        &mut output.suppressed,
    )?;
    rate_limit_delay::collect(request, session, findings, advisories)?;
    postgres_held_client::collect(request, session, findings, advisories, projection)?;
    postgres_explain_write::collect(request, session, findings, advisories, projection)?;
    queue_transaction::collect(request, session, findings, advisories)?;
    relative_imports::collect(request, session, findings, advisories)?;
    correspondence::collect(
        request,
        session,
        correspondence_baselines,
        findings,
        advisories,
    )?;
    coverage::collect(request, session, findings, advisories)
}

pub(super) fn collect_diagnostics_rule(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    rule_id: &str,
    trace_name: &'static str,
    run: impl FnOnce(&DepGraph) -> Result<crate::codebase::rules::analysis_policy::AnalysisDiagnostics>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    if !rule_enabled(request.config, rule_id)
        || (request.dependency_graph.is_none()
            && session.is_some_and(|session| !session.check_consumer_ready(rule_id)))
    {
        return Ok(());
    }
    let graph = request
        .dependency_graph
        .expect("graph rule requires canonical graph");
    let result = crate::perf_trace::rule(trace_name, || run(graph));
    let output = match session {
        Some(session) => session.capture_check_result(rule_id, result)?,
        None => Some(result?),
    };
    if let Some(output) = output {
        findings.extend(output.findings);
        advisories.extend(output.advisories);
    }
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod postgres_identifier_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod prerequisite_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(feature = "test-support")]
pub use rate_limit_delay::collect as collect_rate_limit;
