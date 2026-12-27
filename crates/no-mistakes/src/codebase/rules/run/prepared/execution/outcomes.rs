use super::{
    forbidden_dependencies, queue_no_enqueue_in_transaction, try_canonical_graph_plan, Path,
    Result, FORBIDDEN_CALLS, FORBIDDEN_DEPENDENCIES, NEXTJS_NO_CACHING,
    REQUIRED_ENTRYPOINT_REACHABILITY, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS, UNCONSTRUCTED_ERROR_CLASS,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::rules::postgres_sql_fragment_escape;

pub(super) const GRAPH_CONSUMERS: &[&str] = &[
    TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
    crate::playwright::rules::PLAYWRIGHT_TEST_FLOW,
    FORBIDDEN_CALLS,
    FORBIDDEN_DEPENDENCIES,
    REQUIRED_ENTRYPOINT_REACHABILITY,
    crate::codebase::rules::NO_CROSS_PACKAGE_RELATIVE_IMPORTS,
    crate::codebase::rules::NEXTJS_NO_INTERRUPT_BELOW_LOADING,
    crate::codebase::rules::TEST_CORRESPONDENCE,
    UNCONSTRUCTED_ERROR_CLASS,
    crate::codebase::rules::cross_module::NEVER_REEXPORTS,
    crate::codebase::rules::cross_module::COMPONENT_SPREADS,
    "production-exports-only-used-by-tests",
    "coverage-producer-assertion-owner",
    "test-no-live-repository-scan",
    "query-reached-per-item",
    "entrypoint-effect-barrier",
    "no-single-enqueue-in-loop",
    "queue-rate-limit-error-delay",
    queue_no_enqueue_in_transaction::RULE_ID,
];

/// Only these consumers run after exclusive TS indexes can be released.
/// Keep the two owners of the held-client projection together at the front.
pub(super) const POSTGRES_GRAPH_CONSUMERS: &[&str] = &[
    crate::codebase::rules::postgres_held_client::RULE_ID,
    crate::codebase::rules::postgres_explain_write_rollback::RULE_ID,
    "postgres-no-mutable-sql-registry",
    "postgres-no-unbounded-sql-identifier",
    postgres_sql_fragment_escape::RULE_ID,
];

fn configured_graph_consumers(
    config: &crate::config::v2::NoMistakesConfig,
) -> impl Iterator<Item = &'static str> + '_ {
    GRAPH_CONSUMERS
        .iter()
        .chain(POSTGRES_GRAPH_CONSUMERS)
        .copied()
        .filter(move |consumer| {
            if *consumer == postgres_sql_fragment_escape::RULE_ID {
                postgres_sql_fragment_escape::demands_analysis(config)
            } else if *consumer == crate::codebase::rules::test_no_live_repository_scan::RULE_ID {
                crate::codebase::rules::test_no_live_repository_scan::has_typescript_application(
                    config,
                )
            } else if *consumer == crate::codebase::rules::postgres_explain_write_rollback::RULE_ID
            {
                crate::codebase::rules::postgres_explain_write_rollback::graph_plan(config)
                    .is_some()
            } else {
                config.rule_configured(consumer)
            }
        })
}

// Value-flow failures leave correspondence and import-only checks runnable.
// Their projections must share one graph even when both are configured.
#[doc(hidden)]
pub fn partial_graph_plan(
    config: &crate::config::v2::NoMistakesConfig,
    session: &AnalysisSession,
) -> Option<super::GraphBuildPlan> {
    use crate::codebase::rules::{test_correspondence, TEST_CORRESPONDENCE};

    let imports = forbidden_dependencies::eligible_partial_graph_plan(config)
        .filter(|_| session.check_consumer_ready(FORBIDDEN_DEPENDENCIES));
    let correspondence = test_correspondence::graph_plan(config)
        .filter(|_| session.check_consumer_ready(TEST_CORRESPONDENCE));
    imports
        .into_iter()
        .chain(correspondence)
        .reduce(|mut plan, other| {
            plan.include(other);
            plan
        })
        .filter(|_| session.partial_checks_enabled())
}

pub(super) fn graph_failed(
    config: &crate::config::v2::NoMistakesConfig,
    session: &AnalysisSession,
    error: &anyhow::Error,
) {
    let source = error.downcast_ref::<crate::codebase::check_outcome::CheckInputFailure>();
    for consumer in configured_graph_consumers(config) {
        if consumer == postgres_sql_fragment_escape::RULE_ID
            && source.is_some_and(|failure| failure.file.is_some())
        {
            continue;
        }
        session.record_check_failure(CheckFailure {
            consumer: consumer.into(),
            file: source.and_then(|failure| failure.file.clone()),
            property: source.and_then(|failure| failure.property.clone()),
            message: format!("{error:#}"),
        });
    }
}

pub(super) fn register_demands(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &AnalysisSession,
    inferred: Option<&crate::codebase::config::InferredRoots>,
) -> Result<()> {
    let mut inferred = inferred.cloned().unwrap_or_default();
    for consumer in [NEXTJS_NO_CACHING] {
        for rule in config.rule_applications(consumer) {
            let inputs = match session.capture_check_result(
                consumer,
                crate::codebase::rules::nextjs_no_caching::SourceInputs::new(
                    root,
                    config,
                    rule,
                    &mut inferred,
                ),
            )? {
                Some(inputs) => inputs,
                None => continue,
            };
            session.register_check_demand(
                consumer,
                shared
                    .files()
                    .iter()
                    .filter(|file| inputs.contains(file))
                    .cloned(),
            );
        }
    }
    for consumer in [
        queue_no_enqueue_in_transaction::RULE_ID,
        crate::codebase::rules::postgres_held_client::RULE_ID,
    ] {
        for rule in config.rule_applications(consumer) {
            let selected = crate::codebase::rules::selected_rule_files(
                root,
                config,
                rule,
                shared.graph_file_universe(),
            );
            if let Some(files) = session.capture_check_result(consumer, selected)? {
                session.register_check_demand(consumer, files.iter().cloned());
                for file in files {
                    if let Some(error) = shared
                        .ts
                        .get(&file)
                        .and_then(|facts| facts.parse_error.as_deref())
                    {
                        session.record_check_source_failure(&file, error);
                    }
                }
            }
        }
    }
    for file in shared.files() {
        if let Some(error) = shared
            .ts
            .get(file)
            .and_then(|facts| facts.parse_error.as_deref())
        {
            session.record_check_source_failure(file, error);
        }
    }
    if try_canonical_graph_plan(config)
        .ok()
        .flatten()
        .is_some_and(|plan| plan.ts_fact_plan().needs_value_flow())
    {
        register_value_flow_failures(root, config, shared, session)?;
    }
    if !session.partial_checks_enabled() {
        if let Some(failure) = session.check_failures().first() {
            anyhow::bail!("{}: {}", failure.consumer, failure.located_message());
        }
    }
    Ok(())
}

#[path = "outcomes_value_flow.rs"]
mod value_flow;
use value_flow::register_value_flow_failures;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "value_flow_prerequisite_tests.rs"]
mod budget_tests;
