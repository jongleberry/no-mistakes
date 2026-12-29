mod fragment_escape;

use crate::{
    postgres_explain_write_rollback, postgres_held_client, postgres_no_mutable_sql_registry,
    postgres_no_unbounded_sql_identifier, postgres_undeclared_executors,
};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::rules::rule_enabled;
use no_mistakes_core::codebase::rules::rule_set::{PostgresGraphProjection, PostgresGraphRequest};
use no_mistakes_core::codebase::rules::run::GraphRuleRequest;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(crate) fn collect(
    postgres: PostgresGraphRequest<'_>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
) -> Result<()> {
    let request = postgres.request;
    let session = postgres.session;
    let root = request.root;
    let config = request.config;
    let shared = request.shared;
    let dependency_graph = request.dependency_graph;
    if rule_enabled(config, postgres_no_mutable_sql_registry::RULE_ID) {
        let consumer = postgres_no_mutable_sql_registry::RULE_ID;
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                findings.extend(no_mistakes_core::perf_trace::rule(
                    "analysis.rules.postgres-no-mutable-sql-registry",
                    || {
                        postgres_no_mutable_sql_registry::check_with_graph(
                            root,
                            config,
                            dependency_graph,
                            shared,
                        )
                    },
                )?);
                findings.extend(postgres_undeclared_executors::check(
                    root,
                    config,
                    consumer,
                    shared.graph_file_universe(),
                    shared,
                )?);
                Ok(())
            })();
            finish_consumer(session, consumer, result)?;
        }
    }
    fragment_escape::collect(
        request,
        postgres.prepared_graph,
        session,
        findings,
        advisories,
    )?;
    if rule_enabled(config, postgres_no_unbounded_sql_identifier::RULE_ID) {
        let consumer = postgres_no_unbounded_sql_identifier::RULE_ID;
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                if let Some(session) = session {
                    postgres_no_unbounded_sql_identifier::record_input_failures(
                        root, config, shared, session,
                    )?;
                }
                findings.extend(no_mistakes_core::perf_trace::rule(
                    "analysis.rules.postgres-no-unbounded-sql-identifier",
                    || {
                        postgres_no_unbounded_sql_identifier::check_with_graph(
                            root,
                            config,
                            dependency_graph,
                            shared,
                            request.sources,
                        )
                    },
                )?);
                findings.extend(postgres_undeclared_executors::check(
                    root,
                    config,
                    consumer,
                    shared.graph_file_universe(),
                    shared,
                )?);
                Ok(())
            })();
            finish_consumer(session, consumer, result)?;
        }
    }
    collect_diagnostics_rule(
        request,
        session,
        postgres_held_client::RULE_ID,
        "analysis.rules.postgres-held-client-imported-calls",
        |graph| {
            postgres_held_client::check(root, config, graph, shared, session, postgres.projection)
        },
        findings,
        advisories,
    )?;
    collect_explain_write(request, session, findings, advisories, postgres.projection)
}

fn collect_explain_write(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
    findings: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
    projection: &PostgresGraphProjection,
) -> Result<()> {
    if no_mistakes_core::codebase::rules::postgres_explain_write_rollback::graph_plan(
        request.config,
    )
    .is_none()
    {
        return Ok(());
    }
    let sources = request
        .sources
        .expect("prepared rules provide the request source store");
    collect_diagnostics_rule(
        request,
        session,
        postgres_explain_write_rollback::RULE_ID,
        "analysis.rules.postgres-explain-write-rollback",
        |graph| {
            postgres_explain_write_rollback::diagnostics_with_graph(
                request.root,
                request.config,
                request.shared,
                sources,
                graph,
                projection,
            )
        },
        findings,
        advisories,
    )
}

fn collect_diagnostics_rule(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
    rule_id: &str,
    trace_name: &'static str,
    run: impl FnOnce(&DepGraph) -> Result<AnalysisDiagnostics>,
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
    let result = no_mistakes_core::perf_trace::rule(trace_name, || run(graph));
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

pub(super) fn finish_consumer(
    session: Option<&AnalysisSession>,
    consumer: &str,
    result: Result<()>,
) -> Result<()> {
    if let Some(session) = session {
        session.capture_check_result(consumer, result)?;
        Ok(())
    } else {
        result
    }
}
