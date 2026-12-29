use crate::{postgres_no_mutable_sql_registry, postgres_no_unbounded_sql_identifier};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::postgres_hooks;
use no_mistakes_core::codebase::rules::postgres_undeclared_executors;
use no_mistakes_core::codebase::rules::rule_enabled;
use no_mistakes_core::codebase::rules::rule_set::PostgresGraphRequest;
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
    postgres_hooks::run_graph(postgres, findings, advisories)
}

fn finish_consumer(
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
