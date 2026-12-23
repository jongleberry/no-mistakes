//! `transactionFactories` needs the dependency graph: factory identity is
//! resolved by the held-client rules' matcher.
use super::{CheckFactMap, DepGraph, GraphBuildPlan, Options, RULE_ID};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

use crate::codebase::rules::postgres_held_client::project::ProjectedGraph;
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_postgres_rules::held_client::options::CompiledTransactionFactory;
use no_mistakes_postgres_rules::held_client::FactoryCalls;
use rustc_hash::FxHashMap;

/// Reads every row, not only the applications in the execution scope: once one
/// configures a factory, the codebase rules run all of them.
fn configured(config: &NoMistakesConfig) -> bool {
    config
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.rule == RULE_ID)
        .any(|rule| !rule.rule_options::<Options>().transaction_factories.is_empty())
}

/// The graph this rule needs, only when an application configures a factory.
#[doc(hidden)]
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    configured(config).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        ..Default::default()
    })
}

/// The check with factory handles resolved through the canonical graph. The
/// codebase rules run suppresses these findings with its own.
pub(in crate::codebase::rules) fn diagnostics_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    graph: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    let sources = crate::codebase::rules::source_store_for_files(facts.files());
    super::diagnostics(
        root,
        config,
        facts.files(),
        &sources,
        Some(facts),
        Some(graph),
        true,
    )
}

/// The configured factory opened by the call at an offset of a file. Without the
/// canonical graph no call resolves.
pub(super) fn lookup<'a>(
    projected: Option<&'a ProjectedGraph>,
    factories: &FxHashMap<(String, String), CompiledTransactionFactory>,
) -> impl Fn(&Path, u32) -> Option<CompiledTransactionFactory> + 'a {
    let calls = projected
        .filter(|_| !factories.is_empty())
        .map(|projected| {
            (
                projected,
                FactoryCalls::new(&projected.project, factories),
            )
        });
    move |path, offset| {
        let (projected, calls) = calls.as_ref()?;
        let file = projected.file_id(&normalize_path(path))?;
        calls.resolve(file, offset).cloned()
    }
}
