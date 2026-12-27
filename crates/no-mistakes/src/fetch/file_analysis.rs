use crate::ast;
use crate::codebase::import_lookup::ImportLookup;
use crate::fetch::cache::{Cache, CachedFile};
use crate::fetch::file_facts::ParsedFileCache;
use crate::fetch::imports::{collect_identifier_references, collect_runtime_imports_from_program};
use crate::fetch::resolve::relative_string;
use crate::fetch::types::FetchOccurrence;
use crate::fetch::types::FetchSide;
use crate::fetch::visitor::FetchVisitor;
use anyhow::Result;
use oxc_ast_visit::Visit;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The visit set starts with the importer's side. A `"use client"` or
/// `"use server"` file runs on one side, so a second arrival there adds nothing.
fn resolved_side_is_new(
    visited: &mut HashSet<(PathBuf, bool, bool)>,
    path: &Path,
    is_client: bool,
    inherited: (bool, bool),
) -> bool {
    let (inherited_is_client, is_route_handler) = inherited;
    is_client == inherited_is_client
        || visited.insert((path.to_path_buf(), is_client, is_route_handler))
}

pub fn analyze_file(
    path: &Path,
    root: &Path,
    visited: &mut HashSet<(PathBuf, bool, bool)>,
    fetches: &mut Vec<FetchOccurrence>,
    cache: &mut Cache,
    inherited_is_client: bool,
    inherited_is_route_handler: bool,
) -> Result<bool> {
    analyze_file_inner(
        path,
        root,
        visited,
        fetches,
        cache,
        (inherited_is_client, inherited_is_route_handler),
    )
}

pub(crate) struct VisibleFileAnalysis<'a> {
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
    pub root: &'a Path,
    pub visited: &'a mut HashSet<(PathBuf, bool, bool)>,
    pub fetches: &'a mut Vec<FetchOccurrence>,
    pub cache: &'a mut Cache,
    pub parsed_files: &'a mut ParsedFileCache,
    pub visible_files: &'a crate::fx::PathSet,
    pub lookup: &'a ImportLookup<'a>,
}

pub(crate) fn analyze_file_from_visible_with_facts(
    path: &Path,
    inherited: (bool, bool),
    context: &mut VisibleFileAnalysis<'_>,
) -> Result<bool> {
    let VisibleFileAnalysis {
        session,
        root,
        visited,
        fetches,
        cache,
        parsed_files,
        visible_files,
        lookup,
    } = context;
    let (inherited_is_client, inherited_is_route_handler) = inherited;
    let abs_path = crate::codebase::ts_resolver::normalize_path(path);
    if !visible_files.contains(&abs_path) {
        return Ok(false);
    }
    let visit_key = (
        abs_path.clone(),
        inherited_is_client,
        inherited_is_route_handler,
    );
    if !visited.insert(visit_key.clone()) {
        return Ok(false);
    }
    if let Some(cached_file) = cache.files.get(&visit_key).cloned() {
        if !resolved_side_is_new(
            visited,
            &abs_path,
            cached_file.is_client,
            (inherited_is_client, inherited_is_route_handler),
        ) {
            return Ok(cached_file.is_client);
        }
        // Own calls only. Imports are walked per route, so one call site is counted once per side.
        fetches.extend(cached_file.fetches);
        let imports = cache.imports.get(&abs_path).cloned().unwrap_or_default();
        for import in imports {
            analyze_file_from_visible_with_facts(
                &import,
                (cached_file.is_client, inherited_is_route_handler),
                context,
            )?;
        }
        walk_rendered(
            &abs_path,
            cached_file.is_client,
            inherited_is_route_handler,
            context,
        )?;
        return Ok(cached_file.is_client);
    }

    let Some(facts) = parsed_files.load_with_session(session, &abs_path, root)? else {
        return Ok(false);
    };
    let is_client = !inherited_is_route_handler
        && !facts.has_use_server_directive
        && (inherited_is_client || facts.has_use_client_directive);
    let mut own_fetches = facts.fetches;
    super::paths::Resolution {
        session,
        root,
        lookup,
        cache: parsed_files,
    }
    .apply(&abs_path, facts.paths, &mut own_fetches)?;
    for fetch in &mut own_fetches {
        fetch.side = if is_client {
            FetchSide::Client
        } else {
            FetchSide::Server
        };
        fetch.rsc = !is_client && !inherited_is_route_handler;
    }
    let imports = facts
        .used_imports
        .iter()
        .filter_map(|specifier| lookup.module(specifier, &abs_path))
        .collect::<Vec<_>>();
    #[rustfmt::skip]
    let call = (abs_path.as_path(), is_client, inherited, visit_key, imports, own_fetches);
    let mut walk = |import: &Path, cache: &mut _, visited: &mut _, fetches: &mut _| {
        analyze_file_from_visible_with_facts(
            import,
            (is_client, inherited_is_route_handler),
            &mut VisibleFileAnalysis {
                session,
                root,
                visited,
                fetches,
                cache,
                parsed_files,
                visible_files,
                lookup,
            },
        )?;
        Ok(())
    };
    store_own_calls(cache, visited, fetches, call, &mut walk)?;
    walk_rendered(&abs_path, is_client, inherited_is_route_handler, context)?;
    Ok(is_client)
}

// A module can export multiple wrappers. Follow only the ones rendered by
// this importer, even when another route has already loaded the same module.
fn walk_rendered(
    path: &Path,
    client: bool,
    handler: bool,
    context: &mut VisibleFileAnalysis<'_>,
) -> Result<()> {
    if let Some(targets) = context.parsed_files.rendered.get(path).cloned() {
        for target in targets {
            analyze_file_from_visible_with_facts(
                &target.path,
                (target.client.unwrap_or(client), handler),
                context,
            )?;
        }
    }
    Ok(())
}

include!("file_analysis/legacy.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
