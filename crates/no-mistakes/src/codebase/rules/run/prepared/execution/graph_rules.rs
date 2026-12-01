use super::*;

use crate::codebase::rules::test_correspondence::{self, Baselines};
use crate::codebase::rules::test_no_live_repository_scan::Resolution;

mod coverage;
mod fragment_escape;
mod part0;
mod part1;
mod part2;
mod queue_transaction;
mod rate_limit_delay;
mod relative_imports;
mod request;

pub(super) use request::GraphRuleRequest;

pub(super) fn graph_rule_findings_with_session(
    request: GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let config = session
        .filter(|session| {
            matches!(
                session.check_prerequisite("codebase.canonical-graph"),
                Some(crate::codebase::check_outcome::Prerequisite::Failed(_))
            )
        })
        .map(|session| {
            let mut config = request.config.clone();
            for application in &mut config.rules {
                if application.rule == crate::codebase::rules::POSTGRES_SQL_FRAGMENT_ESCAPE {
                    continue;
                }
                application.enabled &= session.check_consumer_ready(&application.rule);
            }
            config
        });
    let request = GraphRuleRequest {
        config: config.as_ref().unwrap_or(request.config),
        ..request
    };
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    let mut correspondence_baselines = Baselines::default();
    let mut audit_baselines = true;
    if session.is_some_and(|session| session.partial_checks_enabled()) {
        let production = "production-exports-only-used-by-tests";
        if request.config.rule_configured(production) {
            let config = crate::config::v2::NoMistakesConfig {
                rules: request
                    .config
                    .rule_applications(production)
                    .into_iter()
                    .cloned()
                    .collect(),
                ..request.config.clone()
            };
            collect_application(
                &GraphRuleRequest {
                    config: &config,
                    ..request
                },
                session,
                &mut correspondence_baselines,
                &mut findings,
                &mut advisories,
            )?;
        }
        for consumer in super::outcomes::GRAPH_CONSUMERS {
            if *consumer == production {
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
                if matches!(
                    session.and_then(|session| session.check_prerequisite(&key)),
                    Some(crate::codebase::check_outcome::Prerequisite::Failed(_))
                ) {
                    audit_baselines &= *consumer != test_correspondence::RULE_ID;
                    continue;
                }
                let mut config = request.config.clone();
                for (rule, original) in config.rules.iter_mut().zip(&request.config.rules) {
                    rule.enabled &= std::ptr::eq(original, application);
                    if rule.enabled {
                        rule.resolved_application_index.get_or_insert(index + 1);
                    }
                }
                let scoped = GraphRuleRequest {
                    config: &config,
                    ..request
                };
                collect_application(
                    &scoped,
                    session,
                    &mut correspondence_baselines,
                    &mut findings,
                    &mut advisories,
                )?;
            }
        }
    } else {
        collect_application(
            &request,
            session,
            &mut correspondence_baselines,
            &mut findings,
            &mut advisories,
        )?;
    }
    if audit_baselines {
        findings.extend(correspondence_baselines.unused());
    }
    Ok(
        no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics {
            findings,
            advisories,
            suppressed: Vec::new(),
        },
    )
}

fn collect_application(
    request: &GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    correspondence_baselines: &mut Baselines,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    part0::collect(request, session, findings, advisories)?;
    part1::collect(request, session, findings, advisories)?;
    part2::collect(request, session, findings, advisories)?;
    rate_limit_delay::collect(request, session, findings, advisories)?;
    queue_transaction::collect(request, session, findings, advisories)?;
    relative_imports::collect(request, session, findings, advisories)?;
    collect_diagnostics_rule(
        request,
        session,
        test_correspondence::RULE_ID,
        "analysis.rules.test-correspondence",
        |graph| {
            let result = test_correspondence::check(
                request.root,
                request.config,
                graph,
                request.shared.graph_file_universe(),
                request.sources,
                correspondence_baselines,
            );
            if result.is_err() {
                correspondence_baselines.fail();
            }
            result
        },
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
    if !request.config.rule_configured(rule_id)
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
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod prerequisite_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod correspondence_baseline_tests;
