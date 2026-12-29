use super::{
    fragment_escape, postgres_explain_write, postgres_held_client, rule_enabled, Result,
    RuleFinding,
};
use crate::codebase::rules::rule_set::PostgresGraphRequest;

pub(in crate::codebase::rules) fn collect(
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
    if rule_enabled(
        config,
        crate::codebase::rules::POSTGRES_NO_MUTABLE_SQL_REGISTRY,
    ) {
        let consumer = "postgres-no-mutable-sql-registry";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                findings.extend(crate::perf_trace::rule(
                    "analysis.rules.postgres-no-mutable-sql-registry",
                    || {
                        crate::codebase::rules::postgres_no_mutable_sql_registry::check_with_graph(
                            root,
                            config,
                            dependency_graph,
                            shared,
                        )
                    },
                )?);
                findings.extend(
                    crate::codebase::rules::postgres_undeclared_executors::check(
                        root,
                        config,
                        crate::codebase::rules::POSTGRES_NO_MUTABLE_SQL_REGISTRY,
                        shared.graph_file_universe(),
                        shared,
                    )?,
                );
                Ok(())
            })();
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    fragment_escape::collect(
        request,
        postgres.prepared_graph,
        session,
        findings,
        advisories,
    )?;
    if rule_enabled(
        config,
        crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER,
    ) {
        let consumer = "postgres-no-unbounded-sql-identifier";
        if dependency_graph.is_some()
            || session.is_none_or(|session| session.check_consumer_ready(consumer))
        {
            let result = (|| -> Result<()> {
                if let Some(session) = session {
                    crate::codebase::rules::postgres_no_unbounded_sql_identifier::record_input_failures(
                        root, config, shared, session,
                    )?;
                }
                findings.extend(crate::perf_trace::rule(
                    "analysis.rules.postgres-no-unbounded-sql-identifier",
                    || {
                        crate::codebase::rules::postgres_no_unbounded_sql_identifier::check_with_graph(
                            root,
                            config,
                            dependency_graph,
                            shared,
                            request.sources,
                        )
                    },
                )?);
                findings.extend(
                    crate::codebase::rules::postgres_undeclared_executors::check(
                        root,
                        config,
                        crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER,
                        shared.graph_file_universe(),
                        shared,
                    )?,
                );
                Ok(())
            })();
            if let Some(session) = session {
                session.capture_check_result(consumer, result)?;
            } else {
                result?;
            }
        }
    }
    postgres_held_client::collect(request, session, findings, advisories, postgres.projection)?;
    postgres_explain_write::collect(request, session, findings, advisories, postgres.projection)
}
