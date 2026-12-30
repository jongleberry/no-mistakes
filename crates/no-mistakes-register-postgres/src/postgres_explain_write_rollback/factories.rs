//! `transactionFactories` and `rollbackHelpers` need the dependency graph:
//! callee identity is resolved by the held-client rules' matcher.
use super::{CheckFactMap, DepGraph, GraphBuildPlan, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

use crate::postgres_held_client::project::{projected_graph, ProjectedGraph};
use no_mistakes_core::codebase::rules::rule_set::PostgresGraphProjection;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_rules::explain_write_rollback::RollbackHelperOption;
use no_mistakes_postgres_rules::held_client::options::CompiledTransactionFactory;
use no_mistakes_postgres_rules::held_client::EntryCalls;
use rustc_hash::FxHashMap;

/// Reads every row, not only the applications in the execution scope: once one
/// configures a factory or rollback helper, the codebase rules run all of them.
fn configured(config: &NoMistakesConfig) -> bool {
    config
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.rule == RULE_ID)
        .any(|rule| {
            let options = rule.rule_options::<Options>();
            !options.transaction_factories.is_empty() || !options.rollback_helpers.is_empty()
        })
}

/// The graph this rule needs, only when an application configures a factory or
/// rollback helper.
#[doc(hidden)]
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    configured(config).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        ..Default::default()
    })
}

/// The check with factories and rollback helpers resolved through the canonical
/// graph. The codebase rules run suppresses these findings with its own.
pub(crate) fn diagnostics_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    sources: &SourceStore,
    graph: &DepGraph,
    projection: &PostgresGraphProjection,
) -> Result<AnalysisDiagnostics> {
    let projected = projected_graph(projection, &normalize_path(root), graph, facts);
    super::diagnostics(
        root,
        config,
        facts.files(),
        sources,
        facts,
        Some(projected),
        true,
    )
}

/// The configured factory opened by the call spanning a range of a file. Without the
/// canonical graph no call resolves.
pub(super) fn lookup<'a>(
    projected: Option<&'a ProjectedGraph>,
    factories: &FxHashMap<(String, String), CompiledTransactionFactory>,
) -> impl Fn(&Path, (u32, u32)) -> Option<CompiledTransactionFactory> + 'a {
    let calls = projected
        .filter(|_| !factories.is_empty())
        .map(|projected| {
            (
                projected,
                EntryCalls::from_entries(
                    &projected.project,
                    factories
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone())),
                ),
            )
        });
    move |path, span| {
        let (projected, calls) = calls.as_ref()?;
        let file = projected.file_id(&normalize_path(path))?;
        calls.resolve(file, span).cloned()
    }
}

/// Whether the call spanning a range of a file matches a configured rollback
/// helper for the given callback argument index. Without the canonical graph no
/// call matches.
pub(super) fn rollback_helper_lookup<'a>(
    projected: Option<&'a ProjectedGraph>,
    helpers: &[RollbackHelperOption],
) -> impl Fn(&Path, (u32, u32), usize) -> bool + 'a {
    let calls = projected.filter(|_| !helpers.is_empty()).map(|projected| {
        (
            projected,
            EntryCalls::from_entries(
                &projected.project,
                helpers
                    .iter()
                    .map(|h| ((h.module.clone(), h.export.clone()), h.callback_argument)),
            ),
        )
    });
    move |path, span, callback_argument| {
        let Some((projected, calls)) = calls.as_ref() else {
            return false;
        };
        let Some(file) = projected.file_id(&normalize_path(path)) else {
            return false;
        };
        calls.matches(file, span, |&arg| arg == callback_argument)
    }
}
