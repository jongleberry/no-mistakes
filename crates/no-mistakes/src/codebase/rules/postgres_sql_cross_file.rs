//! Bind cross-file SQL analysis to the prepared graph and rule application.
mod adapter;
mod graph;
pub(crate) use graph::graph_plan;
pub(crate) mod low;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub(crate) use no_mistakes_postgres_rules::sql_cross_file::*;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(crate) fn needs_deep_analysis(config: &NoMistakesConfig) -> bool {
    if super::postgres_sql_fragment_escape::demands_analysis(config) {
        return true;
    }
    [
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
    ]
    .iter()
    .any(|id| {
        config.rule_applications(id).iter().any(|rule| {
            config.effective_rule_analysis(rule).map_or(true, |policy| {
                policy.effort != crate::config::v2::Effort::Low
            })
        })
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

/// Borrow one application without copying the request's prepared configuration.
pub(crate) fn check_application(
    root: &Path,
    config: &NoMistakesConfig,
    application: &crate::config::v2::schema::RuleDef,
    graph: &DepGraph,
    facts: &CheckFactMap,
    rule_id: &str,
    visit: impl Fn(&Path, &CompiledOptions, &DepGraph, &CheckFactMap) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    let opts: Options = application.try_rule_options()?;
    let compiled = compile(rule_id, &opts)?;
    let filter = super::path_filter::RulePathFilter::new(root, config, application)?;
    let mut next = visit(root, &compiled, graph, facts)?;
    next.retain(|finding| {
        filter.is_match(&no_mistakes_invocation::RepoPath::resolve_native_path(
            root,
            Path::new(&finding.file),
        ))
    });
    Ok(next)
}
