use crate::fetch::file_facts::{ParsedFileCache, ParsedFileFacts};
use crate::fetch::imports::collect_imports;
use crate::fetch::route_analysis::PreparedImports;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn is_route_handler_file(path: &Path) -> bool {
    path.file_stem().and_then(|stem| stem.to_str()) == Some("route")
}

pub fn route_reaches_target(
    path: &Path,
    target: &Path,
    visited: &mut HashSet<PathBuf>,
    import_cache: &mut HashMap<PathBuf, Vec<PathBuf>>,
) -> Result<bool> {
    let abs_target = target
        .canonicalize()
        .unwrap_or_else(|_| target.to_path_buf());
    route_reaches_target_inner(path, &abs_target, visited, import_cache)
}

/// Prepared state shared by a route-to-target traversal.
#[doc(hidden)]
pub struct RouteTargetFacts<'a> {
    pub root: &'a Path,
    pub visited: &'a mut HashSet<PathBuf>,
    pub parsed_files: &'a mut ParsedFileCache,
    pub prepared: PreparedImports<'a>,
}

#[doc(hidden)]
pub fn route_reaches_target_from_visible_with_facts_and_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    target: &Path,
    facts: &mut RouteTargetFacts<'_>,
) -> Result<bool> {
    let abs_target = crate::codebase::ts_resolver::normalize_path(target);
    route_reaches_target_with_facts_inner(session, path, &abs_target, facts)
}

fn route_reaches_target_with_facts_inner(
    session: &crate::codebase::analysis_session::AnalysisSession,
    path: &Path,
    abs_target: &Path,
    facts: &mut RouteTargetFacts<'_>,
) -> Result<bool> {
    let abs_path = crate::codebase::ts_resolver::normalize_path(path);
    if abs_path == abs_target {
        return Ok(true);
    }
    let visible = facts.prepared.visible_files.contains(&abs_path);
    if !visible || !facts.visited.insert(abs_path.clone()) {
        return Ok(false);
    }

    let read = facts
        .parsed_files
        .load_with_session(session, &abs_path, facts.root)?;
    let Some(ParsedFileFacts { imports, paths, .. }) = read else {
        return Ok(false);
    };
    let lookup = facts.prepared.lookup;
    super::paths::Resolution {
        session,
        root: facts.root,
        lookup,
        cache: facts.parsed_files,
    }
    .prepare_rendered(&abs_path, paths.rendered)?;
    let rendered = facts
        .parsed_files
        .rendered
        .get(&abs_path)
        .cloned()
        .unwrap_or_default();
    for import in imports
        .iter()
        .filter_map(|specifier| lookup.module(specifier, &abs_path))
        .chain(rendered.into_iter().map(|target| target.path))
    {
        if route_reaches_target_with_facts_inner(session, &import, abs_target, facts)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn route_reaches_target_inner(
    path: &Path,
    abs_target: &Path,
    visited: &mut HashSet<PathBuf>,
    import_cache: &mut HashMap<PathBuf, Vec<PathBuf>>,
) -> Result<bool> {
    let abs_path = match path.canonicalize() {
        Ok(p) => p,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    if abs_path == abs_target {
        return Ok(true);
    }
    if !visited.insert(abs_path.clone()) {
        return Ok(false);
    }
    for import in collect_imports(&abs_path, import_cache)? {
        if route_reaches_target_inner(&import, abs_target, visited, import_cache)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn collect_layout_chain_files(route_file: &Path, frontend_root: &Path) -> Vec<PathBuf> {
    collect_layout_chain_files_inner(route_file, frontend_root, None)
}

#[doc(hidden)]
pub fn collect_layout_chain_files_from_visible(
    route_file: &Path,
    frontend_root: &Path,
    visible_files: &crate::fx::PathSet,
) -> Vec<PathBuf> {
    collect_layout_chain_files_inner(route_file, frontend_root, Some(visible_files))
}

fn collect_layout_chain_files_inner(
    route_file: &Path,
    frontend_root: &Path,
    visible_files: Option<&crate::fx::PathSet>,
) -> Vec<PathBuf> {
    let mut layout_files = Vec::new();
    let mut current = route_file.parent();
    while let Some(parent) = current {
        if !parent.starts_with(frontend_root) {
            break;
        }

        for stem in ["layout", "loading", "error", "not-found", "template"] {
            for ext in ["tsx", "ts", "jsx", "js"] {
                let layout_file = parent.join(format!("{stem}.{ext}"));
                if visible_files.map_or_else(
                    || layout_file.is_file(),
                    |visible| visible.contains(&layout_file),
                ) {
                    layout_files.push(layout_file);
                }
            }
        }

        current = parent.parent();
    }

    layout_files
}
