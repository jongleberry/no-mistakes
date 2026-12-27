//! Two adjacent read-only consumers of the prepared call graph.
use super::{collect_application, Baselines, GraphRuleRequest, OnceLock, ProjectedGraph, Result};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{check_application_key, Prerequisite};
use crate::codebase::rules::query_reached_per_item::RULE_ID as QUERY;
use crate::codebase::rules::test_no_live_repository_scan::{
    has_typescript_application, RULE_ID as LIVE,
};
use crate::diagnostics::{current, with_observer, with_timing_kind, TimingKind};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(super) fn failed(session: &AnalysisSession, key: &str) -> bool {
    matches!(
        session.check_prerequisite(key),
        Some(Prerequisite::Failed(_))
    )
}

pub(super) fn eligible(
    request: &GraphRuleRequest<'_>,
    session: &AnalysisSession,
    consumer: &str,
    next: Option<&str>,
) -> bool {
    // Keep multi-application ordering, scoped selection and failed
    // prerequisites on the normal serial path.
    consumer == LIVE
        && next == Some(QUERY)
        && request.dependency_graph.is_some()
        && [LIVE, QUERY].into_iter().all(|id| {
            request.config.rule_execution_selects(id)
                && matches!(request.config.rule_applications(id).as_slice(),
                    [application] if !failed(session, &check_application_key(application, 1)))
        })
        && rayon::current_num_threads() > 1
        && has_typescript_application(request.config)
}

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    session: &AnalysisSession,
    projection: &OnceLock<ProjectedGraph>,
) -> Result<AnalysisDiagnostics> {
    if let Some(observer) = current().filter(|observer| observer.detailed()) {
        observer.increment("graph.parallel_consumer_pairs", 1);
    }
    join(session, |id, session| {
        let config = request.config.scoped_for_rule_execution(id, Some(vec![1]));
        let mut output = AnalysisDiagnostics::default();
        collect_application(
            &GraphRuleRequest {
                config: &config,
                ..*request
            },
            Some(session),
            &mut Baselines::default(),
            &mut output,
            projection,
        )?;
        Ok(output)
    })
}

fn join(
    session: &AnalysisSession,
    collect: impl Fn(&str, &AnalysisSession) -> Result<AnalysisDiagnostics> + Sync,
) -> Result<AnalysisDiagnostics> {
    let observer = current();
    let run = |id, session: &AnalysisSession| {
        with_observer(observer.clone(), || {
            with_timing_kind(TimingKind::Parallel, || collect(id, session))
        })
    };
    // Share prepared resources, but publish query failures and file gaps only
    // after the preceding live scan succeeds. Neither reads the other's output.
    let query_session = session.scoped_checks();
    let (live, query) = rayon::join(|| run(LIVE, session), || run(QUERY, &query_session));
    let mut output = live?;
    for failure in query_session.check_failures() {
        session.record_check_failure(failure);
    }
    for (consumer, file) in query_session.check_file_analysis_gaps() {
        session.record_check_file_analysis_gap(&consumer, &file);
    }
    output.append(query?);
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
