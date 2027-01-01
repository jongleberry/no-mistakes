use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportSources;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::imports::relative_string;
use crate::react_traits::analyze::file::analyze_file;
use crate::react_traits::analyze::link::link_file;
use crate::react_traits::report::types::{
    AggregatedFacts, ComponentFacts, FileConfig, Reported, RootConfig,
};
use anyhow::Result;
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn run_analyze(
    root: &Path,
    config_path: Option<&Path>,
    targets: &[String],
    depth: Option<usize>,
) -> Result<Reported<ComponentFacts>> {
    run_analyze_with_tsconfig(root, config_path, None, targets, depth)
}

/// [`run_analyze`], resolving every import with `tsconfig` when one is given.
pub fn run_analyze_with_tsconfig(
    root: &Path,
    config_path: Option<&Path>,
    tsconfig: Option<&Path>,
    targets: &[String],
    depth: Option<usize>,
) -> Result<Reported<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let observer = crate::diagnostics::current();
    let snapshot = Arc::new(VisiblePathSnapshot::new_observed(&root, observer));
    let session = seeded_session(&root, &snapshot);
    let visible_paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let file_config = project_config(&session, &root, config_path, &visible_paths)?;
    run_analyze_inner_from_visible(
        &root,
        &file_config,
        targets,
        depth,
        &visible_paths,
        (&session, Some(&sources), tsconfig),
    )
}

pub(super) fn project_config(
    session: &AnalysisSession,
    root: &Path,
    config_path: Option<&Path>,
    visible: &[PathBuf],
) -> Result<FileConfig> {
    crate::config::v2::effective_v2_config_path_from_visible(root, config_path, visible)?;
    if let Ok(config) = session.config(root, config_path) {
        return Ok(super::check::file_config_from_loaded(&config));
    }
    // Standalone React also accepts legacy documents with unrelated keys.
    let legacy: RootConfig =
        crate::config::load_config_from_visible(root, config_path, &[".no-mistakes"], visible)?;
    session
        .dataset(root)
        .sources_for(root)
        .configure_reads(root, &legacy.filesystem)?;
    Ok(legacy.into_file_config())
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
    super::targets::discover(&root, file_config, targets, visible_paths)
}

pub(crate) fn run_analyze_inner_from_visible(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    _depth: Option<usize>,
    visible_paths: &[PathBuf],
    (session, sources, tsconfig): (&AnalysisSession, Option<&SourceStore>, Option<&Path>),
) -> Result<Reported<ComponentFacts>> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let visible_files = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<crate::fx::PathSet>();
    let files = discover_react_files_from_visible(&root, file_config, targets, visible_paths)?;
    let imports = ImportSources::from_visible(&root, visible_paths, session, tsconfig)?;
    let lookup = imports.lookup(session);

    let observer = crate::diagnostics::current();
    let analyses: Vec<_> = files
        .par_iter()
        .map(|file| {
            crate::diagnostics::with_observer(observer.clone(), || {
                analyze_file(file, &root, sources, session).map(|analysis| {
                    (
                        analysis.components.len(),
                        link_file(&analysis, &root, file, &lookup),
                    )
                })
            })
        })
        .collect();

    let mut file_cache: HashMap<PathBuf, Vec<ComponentFacts>> = HashMap::new();
    let mut unread = UnreadFiles::new();
    let mut unjudged_files = Vec::new();
    let mut results = Vec::new();
    for (file, analysis) in files.iter().zip(analyses) {
        let path = crate::codebase::ts_resolver::normalize_path(file);
        match analysis {
            Ok((reported, components)) => {
                results.extend(components[..reported].iter().cloned());
                file_cache.insert(path, components);
            }
            Err(failure) => {
                let failure = failure.at(relative_string(&root, file));
                unjudged_files.push(failure.file.clone());
                unread.insert(path, failure);
            }
        }
    }

    let unread = RefCell::new(unread);
    let inputs = ChildInputs {
        visible_files: &visible_files,
        sources,
        lookup: &lookup,
        session,
        unread: &unread,
    };
    for facts in &mut results {
        let visited = &mut HashSet::new();
        let agg = aggregate_children_inner(facts, &mut file_cache, &root, &inputs, visited);
        for failure in &agg.incomplete_files {
            unread
                .borrow_mut()
                .entry(no_mistakes_invocation::RepoPath::resolve_os_path(
                    &root,
                    &failure.file,
                ))
                .or_insert_with(|| failure.clone());
        }
        if agg != AggregatedFacts::default() {
            facts.inherited_from_children = Some(agg);
        }
    }

    let mut incomplete_files: Vec<_> = unread.into_inner().into_values().collect();
    incomplete_files.sort();
    Ok(Reported {
        items: results,
        incomplete_files,
        unjudged_files,
    })
}

mod aggregate;
use aggregate::{aggregate_children_inner, ChildInputs, UnreadFiles};
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
