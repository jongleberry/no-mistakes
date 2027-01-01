use super::super::reachable;
use anyhow::Result;
use dashmap::DashMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_resolver::ImportResolution;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn collect(
    graph: &DepGraph,
    test_file: &Path,
    visible_files: &no_mistakes_core::fx::PathSet,
    resolver: &dyn ImportResolution,
    file_cache: &DashMap<PathBuf, Arc<reachable::CachedFileFacts>>,
    excluded: &HashSet<PathBuf>,
) -> Result<HashSet<PathBuf>> {
    super::super::setup_helper_graph::collect(
        (graph, None),
        test_file,
        visible_files,
        excluded,
        |file| {
            let facts = reachable::get_or_cache_file(file, Some(file_cache))?;
            Ok(resolve_mock_specifiers(
                &facts.facts.mock_specifiers,
                file,
                resolver,
                None,
            ))
        },
        |_| HashSet::new(),
        |_| {},
    )
}

pub(super) fn collect_setup(
    graph: &DepGraph,
    setup: &Path,
    visible_files: &no_mistakes_core::fx::PathSet,
    resolver: &dyn ImportResolution,
    file_cache: &DashMap<PathBuf, Arc<reachable::CachedFileFacts>>,
    excluded: &HashSet<PathBuf>,
) -> Result<HashSet<PathBuf>> {
    super::super::setup_helper_graph::collect(
        (graph, None),
        setup,
        visible_files,
        excluded,
        |file| {
            let facts = reachable::get_or_cache_file(file, Some(file_cache))?;
            Ok(resolve_mock_specifiers(
                &facts.facts.mock_specifiers,
                file,
                resolver,
                None,
            ))
        },
        |_| HashSet::new(),
        |_| {},
    )
}
pub(crate) fn resolve_mock_specifiers(
    specifiers: &[String],
    file: &Path,
    resolver: &dyn ImportResolution,
    graph_files: Option<&super::GraphFiles>,
) -> HashSet<PathBuf> {
    specifiers
        .iter()
        .map(|name| super::resolve_one(name, file, resolver, graph_files))
        .collect()
}
