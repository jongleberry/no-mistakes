use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportSources;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::react_traits::analyze::file::analyze_file;
use crate::react_traits::analyze::link::link_components;
use crate::react_traits::pipeline::glob::expand_globs_from_files;
use crate::react_traits::report::types::{AggregatedFacts, ComponentFacts, FileConfig, RootConfig};
use anyhow::Result;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn run_analyze(
    root: &Path,
    config_path: Option<&Path>,
    targets: &[String],
    depth: Option<usize>,
) -> Result<Vec<ComponentFacts>> {
    run_analyze_with_tsconfig(root, config_path, None, targets, depth)
}

/// [`run_analyze`], resolving every import with `tsconfig` when one is given.
pub fn run_analyze_with_tsconfig(
    root: &Path,
    config_path: Option<&Path>,
    tsconfig: Option<&Path>,
    targets: &[String],
    depth: Option<usize>,
) -> Result<Vec<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let observer = crate::diagnostics::current();
    let snapshot = Arc::new(VisiblePathSnapshot::new_observed(&root, observer));
    let session = seeded_session(&root, &snapshot);
    let visible_paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let stems = [".no-mistakes"];
    let root_config: RootConfig =
        crate::config::load_config_from_visible(&root, config_path, &stems, &visible_paths)?;
    let file_config = root_config.into_file_config();
    run_analyze_inner_from_visible(
        &root,
        &file_config,
        targets,
        depth,
        &visible_paths,
        (&session, Some(&sources), tsconfig),
    )
}

/// A session that resolves imports against the files this command listed.
pub(super) fn seeded_session(
    root: &Path,
    snapshot: &Arc<VisiblePathSnapshot>,
) -> Arc<AnalysisSession> {
    let session = AnalysisSession::new(crate::diagnostics::current());
    session.insert_visible_paths(root, Arc::clone(snapshot));
    session
}

/// Discover the candidate React source files for an analysis run.
///
/// Expands `targets` (defaulting to all TS/JS extensions) from `root` first, and
/// only falls back to the configured `frontend_root` when the root yields no
/// matches. Shared by `run_analyze` and `run_usages` so both scan the same
/// universe.
pub(crate) fn discover_react_files_from_visible(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    visible_paths: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let default_targets;
    let targets = if targets.is_empty() {
        default_targets = vec![
            "**/*.tsx".to_string(),
            "**/*.ts".to_string(),
            "**/*.jsx".to_string(),
            "**/*.js".to_string(),
        ];
        default_targets.as_slice()
    } else {
        targets
    };
    // Expand globs from root first; only fall back to frontend_root when root yields no matches.
    // Skip the frontend_root.exists() gate entirely when patterns match at root level.
    let from_root = expand_globs_from_files(&root, targets, visible_paths)?;
    if !from_root.is_empty() {
        return Ok(from_root);
    }
    let frontend_root = super::resolve_frontend_root(&root, file_config)?;
    expand_globs_from_files(&frontend_root, targets, visible_paths)
}

pub(crate) fn run_analyze_inner_from_visible(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    _depth: Option<usize>,
    visible_paths: &[PathBuf],
    (session, sources, tsconfig): (&AnalysisSession, Option<&SourceStore>, Option<&Path>),
) -> Result<Vec<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let visible_files = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let files = discover_react_files_from_visible(&root, file_config, targets, visible_paths)?;
    let imports = ImportSources::from_visible(&root, visible_paths, session, tsconfig)?;
    let lookup = imports.lookup(session);

    let mut file_cache: HashMap<PathBuf, Vec<ComponentFacts>> = HashMap::new();
    let observer = crate::diagnostics::current();
    let analyses = files
        .par_iter()
        .map(|file| {
            crate::diagnostics::with_observer(observer.clone(), || {
                analyze_file(file, &root, sources).map(|analysis| {
                    let components = link_components(&analysis.components, &root, file, &lookup);
                    (file.clone(), components)
                })
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let mut results = Vec::new();
    for (file, components) in analyses {
        file_cache.insert(
            crate::codebase::ts_resolver::normalize_path(&file),
            components.clone(),
        );
        results.extend(components);
    }

    let mut all_results = Vec::new();
    for mut facts in results {
        let agg = aggregate_children_inner(
            &facts,
            &mut file_cache,
            &root,
            &ChildInputs {
                visible_files: &visible_files,
                sources,
                lookup: &lookup,
            },
            &mut HashSet::new(),
        )?;
        if agg != AggregatedFacts::default() {
            facts.inherited_from_children = Some(agg);
        }
        all_results.push(facts);
    }

    Ok(all_results)
}

mod aggregate;
use aggregate::{aggregate_children_inner, ChildInputs};
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
