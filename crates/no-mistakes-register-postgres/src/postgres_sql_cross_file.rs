//! Bind cross-file SQL analysis to the prepared graph and rule application.
pub(crate) mod low;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
pub(crate) use no_mistakes_postgres_rules::sql_cross_file::*;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Borrow one application without copying the request's prepared configuration.
pub(crate) fn check_application(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    application: &no_mistakes_core::config::v2::schema::RuleDef,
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
