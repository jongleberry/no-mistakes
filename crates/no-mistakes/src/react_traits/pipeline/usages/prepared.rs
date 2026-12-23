//! The `analyzeProject()` path: the same report over the request's prepared
//! facts and resolver inputs.

use super::helpers::{self, filter_importers, is_story, is_test, same_path, split_target};
use super::link::Linker;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfigCatalog};
use crate::codebase::ts_symbols::FileSymbols;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::imports::relative_string;
use crate::react_traits::pipeline::run::discover_react_files_from_visible;
use crate::react_traits::report::types::{UsagesReport, UsagesTarget};
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the request already holds to resolve imports.
pub struct UsageResolution<'a> {
    pub catalog: &'a TsConfigCatalog,
    pub visible_paths: &'a [PathBuf],
    pub workspace: &'a IndexedWorkspaceMap,
    pub session: &'a crate::codebase::analysis_session::AnalysisSession,
}

fn prepared_target_path(root: &Path, target_abs: &Path) -> PathBuf {
    let path = root
        .canonicalize()
        .ok()
        .and_then(|canonical_root| {
            target_abs
                .strip_prefix(&canonical_root)
                .ok()
                .and_then(|relative| {
                    no_mistakes_invocation::RepoPath::from_relative_os_path(relative).ok()
                })
                .map(|repo_path| repo_path.to_os_path(root))
        })
        .unwrap_or_else(|| target_abs.to_path_buf());
    crate::codebase::ts_resolver::normalize_path(&path)
}

pub fn run_usages_with_loaded_config_and_facts(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    target: &str,
    scan_targets: &[String],
    include: &super::UsagesInclude,
    shared: &crate::codebase::check_facts::CheckFactMap,
    resolution: &UsageResolution<'_>,
) -> Result<UsagesReport> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let file_config = crate::react_traits::pipeline::check::file_config_from_loaded(config);
    let (path_part, symbol) = split_target(target);
    let candidate = crate::react_traits::pipeline::resolve_existing_target(&root, path_part)?;
    let target_abs = candidate.canonicalize()?;
    let files =
        discover_react_files_from_visible(&root, &file_config, scan_targets, shared.files())?;
    let facts: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let facts = shared.ts.get(file)?.react_usages.as_ref()?;
            Some((file, facts))
        })
        .collect();
    let graph_files = GraphFiles::from_files(
        resolution
            .visible_paths
            .iter()
            .map(|path| crate::codebase::ts_resolver::normalize_path(path))
            .collect(),
    );
    let symbols = |path: &Path| -> Option<Arc<FileSymbols>> {
        shared.ts.get(path).and_then(|facts| facts.symbols.clone())
    };
    let linker = Linker {
        resolver: ScopedImportResolver::new_in_session(
            resolution.catalog,
            &graph_files,
            resolution.session,
        ),
        workspace: resolution.workspace,
        files: &graph_files,
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let (callsites, importers) = super::report::matches(&root, &facts, &linker);
    let prop_types = include.prop_types.then(|| {
        let normalized_candidate = crate::codebase::ts_resolver::normalize_path(&candidate);
        shared
            .ts
            .get(&prepared_target_path(&root, &target_abs))
            .or_else(|| {
                same_path(&normalized_candidate, &target_abs)
                    .then(|| shared.ts.get(&normalized_candidate))
                    .flatten()
            })
            .and_then(|facts| facts.symbols.as_ref())
            .map(|symbols| helpers::prop_type_names_from_symbols(symbols.as_ref()))
            .unwrap_or_default()
    });
    Ok(UsagesReport {
        target: UsagesTarget {
            file: relative_string(&root, &candidate),
            symbol,
        },
        callsites,
        stories: include
            .stories
            .then(|| filter_importers(&importers, is_story)),
        tests: include.tests.then(|| filter_importers(&importers, is_test)),
        prop_types,
    })
}
