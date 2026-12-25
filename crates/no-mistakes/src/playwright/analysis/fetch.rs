use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::{ImportSources, PreparedImportParts};
use crate::fetch::cache::Cache;
use crate::fetch::file_facts::ParsedFileCache;
use crate::fetch::resolve::relative_string;
use crate::fetch::route_analysis::{
    collect_route_fetches_from_visible_with_facts_and_session, PreparedImports,
};
use crate::playwright::analysis::types::FetchIndex;
use crate::routes::Route;
use no_mistakes_ts_facts::unread::IncompleteFile;
use std::path::Path;

/// The fetch calls of each route file, and the files whose calls are unknown.
pub(crate) type RouteFetches = (FetchIndex, Vec<IncompleteFile>);

pub(crate) fn collect_fetches_for_routes_from_snapshot(
    routes: &[Route],
    frontend_root: &Path,
    root: &Path,
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
) -> anyhow::Result<RouteFetches> {
    let parsed_files = ParsedFileCache::default();
    let session = AnalysisSession::new(crate::diagnostics::current());
    let request = (&*session, None);
    collect(routes, frontend_root, root, snapshot, parsed_files, request)
}

pub(crate) fn collect_fetches_for_routes_from_snapshot_with_facts(
    routes: &[Route],
    frontend_root: &Path,
    root: &Path,
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
    facts: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    session: Option<&AnalysisSession>,
) -> anyhow::Result<RouteFetches> {
    let mut parsed_files = ParsedFileCache::default();
    for path in facts.playwright_source_files().unwrap_or_default() {
        match facts.get_playwright_fetch_facts(path) {
            Some(Ok(file_facts)) => parsed_files.insert(path.clone(), file_facts),
            Some(Err(failure)) => parsed_files.insert_failure(path.clone(), failure),
            None => parsed_files.insert_missing(path.clone()),
        }
    }
    let own_session;
    let session = match session {
        Some(session) => session,
        None => {
            own_session = AnalysisSession::new(crate::diagnostics::current());
            &own_session
        }
    };
    let request = (session, facts.playwright_imports());
    collect(routes, frontend_root, root, snapshot, parsed_files, request)
}

fn collect(
    routes: &[Route],
    frontend_root: &Path,
    root: &Path,
    snapshot: &crate::playwright::fsutil::VisiblePathSnapshot,
    mut parsed_files: ParsedFileCache,
    (session, prepared_imports): (&AnalysisSession, Option<PreparedImportParts>),
) -> anyhow::Result<RouteFetches> {
    let visible_paths = snapshot.paths_for(root);
    let visible_files = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let sources = snapshot.source_store_for(root);
    let imports = ImportSources::from_prepared(root, &visible_paths, &sources, prepared_imports);
    let lookup = imports.lookup(session);
    let prepared = PreparedImports {
        visible_files: &visible_files,
        lookup: &lookup,
    };
    let mut cache = Cache {
        files: std::collections::HashMap::new(),
        imports: std::collections::HashMap::new(),
    };
    let mut index = FetchIndex::new();
    for route in routes {
        let fetches = collect_route_fetches_from_visible_with_facts_and_session(
            session,
            route,
            frontend_root,
            root,
            &mut cache,
            &mut parsed_files,
            prepared,
        );
        index.insert(relative_string(root, &route.file), fetches?);
    }
    Ok((index, parsed_files.incomplete_files(root)))
}
