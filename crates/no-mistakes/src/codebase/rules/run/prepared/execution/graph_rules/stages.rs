use super::super::{
    outcomes::{GRAPH_CONSUMERS, POSTGRES_GRAPH_CONSUMERS},
    GraphStage,
};
use super::{
    collect_application, parallel, rule_enabled, test_correspondence, Baselines, GraphRuleRequest,
    OnceLock, Result,
};

impl GraphStage {
    pub(crate) fn can_stage(config: &crate::config::v2::NoMistakesConfig) -> bool {
        config.rule_configured(crate::codebase::rules::postgres_held_client::RULE_ID)
            || crate::codebase::rules::postgres_explain_write_rollback::graph_plan(config).is_some()
    }

    fn consumers(self) -> impl Iterator<Item = &'static str> {
        let first = if self == Self::Postgres {
            &[][..]
        } else {
            GRAPH_CONSUMERS
        };
        let last = if self == Self::BeforePostgres {
            &[][..]
        } else {
            POSTGRES_GRAPH_CONSUMERS
        };
        first.iter().chain(last).copied()
    }
}

pub(in crate::codebase::rules::run::prepared::execution) fn collect_stage(
    stage: GraphStage,
    request: GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    let mut output = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut correspondence_baselines = Baselines::default();
    let mut audit_baselines = true;
    // Built by the first rule that needs it, then lent to the others.
    let mut projection = OnceLock::new();
    if let Some(partial) = session.filter(|session| session.partial_checks_enabled()) {
        let canonical_graph_failed = parallel::failed(partial, "codebase.canonical-graph");
        let production = "production-exports-only-used-by-tests";
        if stage != GraphStage::Postgres
            && rule_enabled(request.config, production)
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
        let mut consumers = stage.consumers().peekable();
        while let Some(consumer) = consumers.next() {
            // The two projection users are adjacent. Free their call rows
            // before building any subsequent SQL analysis indexes.
            if consumer == crate::codebase::rules::POSTGRES_NO_MUTABLE_SQL_REGISTRY {
                projection.take();
            }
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
        output
            .findings
            .extend(correspondence_baselines.unused(&request.config.unused_allow_policies));
    }
    Ok(output)
}
