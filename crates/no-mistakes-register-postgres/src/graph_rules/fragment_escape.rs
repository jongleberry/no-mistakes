use super::finish_consumer;
use crate::postgres_sql_fragment_escape as fragment_escape;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig;
use no_mistakes_core::codebase::rules::rule_enabled;
use no_mistakes_core::codebase::rules::run::GraphRuleRequest;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn collect(
    request: &GraphRuleRequest<'_>,
    prepared_graph: Option<&PreparedGraphConfig>,
    session: Option<&AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    let config = request.config;
    let shared = request.shared;
    let root = request.root;
    let dependency_graph = request.dependency_graph;
    let consumer = fragment_escape::RULE_ID;
    if !rule_enabled(config, consumer) {
        return Ok(());
    }
    if dependency_graph.is_some()
        || session.is_none_or(|session| session.check_consumer_ready(consumer))
        || session.is_some_and(|session| session.partial_checks_enabled())
    {
        let result = (|| -> Result<()> {
            let resolution = session
                .zip(request.tsconfig_catalog.zip(prepared_graph))
                .filter(|_| {
                    no_mistakes_core::codebase::rules::postgres_sql_fragment_escape::demands_analysis(
                        config,
                    )
                })
                .map(|(session, (catalog, prepared))| {
                    fragment_escape::FragmentImportResolution::new(
                        session,
                        catalog,
                        prepared.workspace(),
                        shared.graph_file_universe(),
                    )
                });
            let report = no_mistakes_core::perf_trace::rule(
                "analysis.rules.postgres-sql-fragment-escape",
                || {
                    fragment_escape::check_with_graph(
                        root,
                        config,
                        dependency_graph,
                        shared,
                        request.sources,
                        resolution.as_ref(),
                    )
                },
            )?;
            if let Some(session) = session {
                for file in &report.unjudged {
                    session.record_check_file_analysis_gap(consumer, file);
                }
                for gap in report.gaps {
                    session.record_check_failure(gap);
                }
            } else if let Some(gap) = report.gaps.first() {
                anyhow::bail!("{}: {}", gap.consumer, gap.located_message());
            }
            findings.extend(report.findings);
            advisories.extend(report.advisories);
            Ok(())
        })();
        finish_consumer(session, consumer, result)?;
    }
    Ok(())
}
