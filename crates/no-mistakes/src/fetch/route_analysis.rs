use crate::codebase::import_lookup::ImportLookup;
use crate::fetch::cache::Cache;
use crate::fetch::file_analysis::{
    analyze_file, analyze_file_from_visible_with_facts, VisibleFileAnalysis,
};
use crate::fetch::file_facts::ParsedFileCache;
use crate::fetch::import_routes::is_route_handler_file;
use crate::fetch::types::FetchOccurrence;
use crate::routes::Route;
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn collect_route_fetches(
    route: &Route,
    frontend_root: &Path,
    root: &Path,
    cache: &mut Cache,
) -> Result<Vec<FetchOccurrence>> {
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    collect_route_fetches_inner(&session, route, frontend_root, root, cache, None)
}

#[doc(hidden)]
pub fn collect_route_fetches_from_visible_with_facts(
    route: &Route,
    frontend_root: &Path,
    root: &Path,
    cache: &mut Cache,
    parsed_files: &mut ParsedFileCache,
    prepared: PreparedImports<'_>,
) -> Result<Vec<FetchOccurrence>> {
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    collect_route_fetches_from_visible_with_facts_and_session(
        &session,
        route,
        frontend_root,
        root,
        cache,
        parsed_files,
        prepared,
    )
}

/// The files a traversal may visit, and what resolves their imports.
#[derive(Clone, Copy)]
pub struct PreparedImports<'a> {
    pub visible_files: &'a crate::fx::PathSet,
    pub lookup: &'a ImportLookup<'a>,
}

/// Traverse prepared fetch facts using the caller-owned source/parse session.
#[doc(hidden)]
pub fn collect_route_fetches_from_visible_with_facts_and_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    route: &Route,
    frontend_root: &Path,
    root: &Path,
    cache: &mut Cache,
    parsed_files: &mut ParsedFileCache,
    prepared: PreparedImports<'_>,
) -> Result<Vec<FetchOccurrence>> {
    collect_route_fetches_inner(
        session,
        route,
        frontend_root,
        root,
        cache,
        Some((parsed_files, prepared)),
    )
}

fn collect_route_fetches_inner(
    session: &crate::codebase::analysis_session::AnalysisSession,
    route: &Route,
    frontend_root: &Path,
    root: &Path,
    cache: &mut Cache,
    prepared: Option<(&mut ParsedFileCache, PreparedImports<'_>)>,
) -> Result<Vec<FetchOccurrence>> {
    let route_is_page = route.file.file_stem().and_then(|s| s.to_str()) == Some("page");
    let route_is_route_handler = is_route_handler_file(&route.file);

    let mut visited = HashSet::new();
    let mut fetches = Vec::new();
    let mut traversal = FetchTraversal {
        root,
        visited: &mut visited,
        fetches: &mut fetches,
        cache,
        prepared,
        session,
    };
    let _route_is_client = traversal.analyze(&route.file, (false, route_is_route_handler))?;

    if route_is_page {
        collect_page_layout_fetches(route, frontend_root, &mut traversal)?;
    }

    fetches.sort();
    Ok(fetches)
}

fn collect_page_layout_fetches(
    route: &Route,
    frontend_root: &Path,
    traversal: &mut FetchTraversal<'_>,
) -> Result<()> {
    let route_is_route_handler = is_route_handler_file(&route.file);
    let mut current = route.file.parent();
    while let Some(parent) = current {
        if !parent.starts_with(frontend_root) {
            break;
        }

        for stem in ["layout", "loading", "error", "not-found", "template"] {
            for ext in ["tsx", "ts", "jsx", "js"] {
                let layout_file = parent.join(format!("{stem}.{ext}"));
                if traversal.prepared.as_ref().map_or_else(
                    || layout_file.is_file(),
                    |(_, prepared)| prepared.visible_files.contains(&layout_file),
                ) {
                    traversal.analyze(&layout_file, (false, route_is_route_handler))?;
                }
            }
        }
        current = parent.parent();
    }
    Ok(())
}

struct FetchTraversal<'a> {
    root: &'a Path,
    visited: &'a mut HashSet<(PathBuf, bool, bool)>,
    fetches: &'a mut Vec<FetchOccurrence>,
    cache: &'a mut Cache,
    prepared: Option<(&'a mut ParsedFileCache, PreparedImports<'a>)>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
}

impl FetchTraversal<'_> {
    fn analyze(&mut self, path: &Path, inherited: (bool, bool)) -> Result<bool> {
        let Some((parsed_files, prepared)) = &mut self.prepared else {
            let (inherited_is_client, inherited_is_route_handler) = inherited;
            return analyze_file(
                path,
                self.root,
                self.visited,
                self.fetches,
                self.cache,
                inherited_is_client,
                inherited_is_route_handler,
            );
        };
        analyze_file_from_visible_with_facts(
            path,
            inherited,
            &mut VisibleFileAnalysis {
                session: self.session,
                root: self.root,
                visited: self.visited,
                fetches: self.fetches,
                cache: self.cache,
                parsed_files,
                visible_files: prepared.visible_files,
                lookup: prepared.lookup,
            },
        )
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
