use super::{rule_enabled, GraphRuleRequest, Result, RuleFinding};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::PreparedGraphConfig;
use crate::codebase::rules::postgres_sql_fragment_escape as fragment_escape;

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
    if rule_enabled(config, crate::codebase::rules::POSTGRES_SQL_FRAGMENT_ESCAPE) {
        let consumer = "postgres-sql-fragment-escape";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
            || session.is_some_and(|session| session.partial_checks_enabled())
        {
            let result = (|| -> Result<()> {
                let resolution = session
                    .zip(request.tsconfig_catalog.zip(prepared_graph))
                    .filter(|_| fragment_escape::demands_analysis(config))
                    .map(|(session, (catalog, prepared))| {
                        fragment_escape::FragmentImportResolution::new(
                            session,
                            catalog,
                            prepared.workspace(),
                            shared.graph_file_universe(),
                        )
                    });
                let report =
                    crate::perf_trace::rule("analysis.rules.postgres-sql-fragment-escape", || {
                        fragment_escape::check_with_graph(
                            root,
                            config,
                            dependency_graph,
                            shared,
                            request.sources,
                            resolution.as_ref(),
                        )
                    })?;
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
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    Ok(())
}
