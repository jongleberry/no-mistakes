use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use anyhow::Result;

pub fn require_import_sources(
    consumer: &str,
    graph: &DepGraph,
    roots: &[NodeId],
    max_depth: Option<usize>,
) -> Result<()> {
    require_sources(consumer, graph, roots, max_depth, None)
}

#[doc(hidden)]
pub fn require_sources(
    consumer: &str,
    graph: &DepGraph,
    roots: &[NodeId],
    max_depth: Option<usize>,
    runtime: Option<&crate::codebase::dependencies::graph::TestRuntimeEdges>,
) -> Result<()> {
    if graph.parse_errors().next().is_none() {
        return Ok(());
    }
    let required = match runtime {
        None => graph.runtime_import_sources_with_root_mocks(roots, max_depth),
        Some(_) => graph.import_sources_with_projection(roots, max_depth, runtime),
    };
    require_files(consumer, graph, required)
}

#[doc(hidden)]
pub fn require_files(
    consumer: &str,
    graph: &DepGraph,
    required: impl IntoIterator<Item = std::path::PathBuf>,
) -> Result<()> {
    for file in required {
        if let Some(error) = graph.parse_error(&file) {
            return Err(crate::codebase::check_outcome::CheckInputFailure::source(
                file.clone(),
                format!(
                    "{consumer}: required source {} could not be analyzed: {error}",
                    file.display()
                ),
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
