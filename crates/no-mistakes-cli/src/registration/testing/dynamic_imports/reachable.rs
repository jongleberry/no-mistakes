use super::ast;
use anyhow::{Context, Result};
use dashmap::DashMap;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::codebase::ts_resolver::ImportResolution;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::report::{
    collect_outcome, ReachableResult,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod deferred;
mod named_roots;
mod unused;
pub(super) use named_roots::named_roots;
#[cfg(test)]
pub(super) mod test_api;

pub(super) struct CachedFileFacts {
    pub(super) source: String,
    pub(super) facts: ast::TestFacts,
}

#[derive(Default)]
pub(super) struct Delayed {
    pub(super) before: std::collections::HashMap<PathBuf, super::checker::Coverage>,
    pub(super) covered_edges: std::collections::HashMap<PathBuf, HashSet<PathBuf>>,
    pub(super) cuts: HashSet<PathBuf>,
    pub(super) preloaded: HashSet<PathBuf>,
    pub(super) common: Option<super::checker::Coverage>,
    pub(super) by_loader:
        std::collections::HashMap<(PathBuf, u32), Option<super::checker::Coverage>>,
    pub(super) eager: Option<super::checker::Coverage>,
    pub(super) gaps: super::checker::TimingGaps,
    pub(super) track_loaders: bool,
}

pub(super) fn collect_with_deferred_suppression(
    ctx: ReachableContext<'_>,
    test_file: &Path,
    mocks: &HashSet<PathBuf>,
    delayed: Delayed,
    dependency_cache: &DashMap<PathBuf, Arc<Vec<PathBuf>>>,
    defer_suppression: bool,
) -> Result<ReachableResult> {
    deferred::collect(
        ctx,
        test_file,
        mocks,
        delayed,
        dependency_cache,
        defer_suppression,
    )
}

pub(super) struct ReachableContext<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) runtime: super::runtime::Runtime<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: Option<&'a GraphFiles>,
    pub(super) file_universe: Option<&'a no_mistakes_core::fx::PathSet>,
    pub(super) shared: Option<&'a CheckFactMap>,
    pub(super) file_cache: Option<&'a DashMap<PathBuf, Arc<CachedFileFacts>>>,
    /// See [`named_roots`].
    pub(super) named_roots: &'a [PathBuf],
}

pub(super) fn get_or_cache_file(
    file: &Path,
    cache: Option<&DashMap<PathBuf, Arc<CachedFileFacts>>>,
) -> Result<Arc<CachedFileFacts>> {
    if let Some(cache) = cache {
        if let Some(cached) = cache.get(file) {
            return Ok(cached.clone());
        }
        let source = std::fs::read_to_string(file)
            .context(format!("failed to read dependency file {}", file.display()))?;
        let facts = ast::extract(file, &source)?;
        let arc = Arc::new(CachedFileFacts { source, facts });
        cache.insert(file.to_path_buf(), arc.clone());
        return Ok(arc);
    }
    let source = std::fs::read_to_string(file)
        .context(format!("failed to read dependency file {}", file.display()))?;
    let facts = ast::extract(file, &source)?;
    Ok(Arc::new(CachedFileFacts { source, facts }))
}

fn is_under_skipped_dir(ctx: &ReachableContext<'_>, file: &Path) -> bool {
    let skip = no_mistakes_core::codebase::rules::skip_dir_set(ctx.config);
    no_mistakes_core::codebase::ts_source::is_under_skipped_dir(ctx.root, file, &skip)
        && !no_mistakes_core::codebase::rules::file_allowed_by_roots_and_skip(
            ctx.root,
            &skip,
            file,
            ctx.named_roots,
        )
}

impl Delayed {
    // An independent static or transitive path can still run the initializer.
    fn retain_exclusive(&mut self, ctx: &ReachableContext<'_>, test: &Path) {
        use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
        if self.cuts.is_empty() {
            return;
        }
        let edges = ctx.graph.test_runtime_edges(ctx.runtime.map(|r| r.0));
        // Restoring one real module can expose another candidate's importer.
        loop {
            let prior = self.cuts.len();
            let reachable = super::runtime::runtime_deps_excluding_mocks(
                ctx.graph,
                ctx.runtime,
                test.to_owned(),
                ctx.file_universe,
                &self.cuts,
            )
            .into_iter()
            .collect::<HashSet<_>>();
            self.cuts.retain(|path| {
                edges
                    .reverse_neighbors(&NodeId::file(path))
                    .is_some_and(|neighbors| {
                        neighbors.iter().all(|(node, kind)| match node.as_file() {
                            Some(file) if file != test && !reachable.contains(file) => true,
                            Some(file) => {
                                *kind == EdgeKind::DynamicImport
                                    && self
                                        .covered_edges
                                        .get(file)
                                        .is_some_and(|targets| targets.contains(path))
                            }
                            None => false,
                        })
                    })
            });
            if self.cuts.len() == prior || self.cuts.is_empty() {
                break;
            }
        }
    }
}
