//! Reverse JSX usage query: given a component file (optionally `path#Symbol`),
//! find every JSX callsite that renders it, the stories/tests that import it, and
//! the prop type names it exports.

pub(crate) mod dynamic;
mod gaps;
mod helpers;
mod link;
mod loader;
mod prepared;
mod read;
mod report;
mod selection;

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::import_lookup::ImportSources;
use crate::codebase::ts_source::facts::react_analysis::usages::UsageFileFacts;
use crate::imports::relative_string;
use crate::react_traits::analyze::import_table::build_import_table;
use crate::react_traits::analyze::jsx_callsites::collect_jsx_callsites;
use crate::react_traits::pipeline::run::discover_react_files_from_visible;
use crate::react_traits::report::types::UsagesReport;
use anyhow::Result;
use helpers::{filter_importers, is_story, is_test, prop_type_names_with_sources, split_target};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use helpers::UsagesInclude;
pub use prepared::run_usages_with_loaded_config_and_facts;

pub fn collect_usage_file_facts(
    file: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> UsageFileFacts {
    let import_table = build_import_table(program);
    let locals = crate::react_traits::analyze::jsx_resolve::collect_local_components(program);
    let loaders = dynamic::bindings(program, &import_table, source, file, &locals);
    let imports = import_table
        .values()
        .chain(loaders.bindings.values())
        .filter_map(|entry| {
            let specifier = entry.module.to_str()?;
            Some((specifier.to_string(), entry.exported_name.clone()))
        })
        .collect();
    let callsites = collect_jsx_callsites(
        program,
        &import_table,
        &loaders,
        &locals,
        &file.to_path_buf(),
        source,
        semantic,
    );
    UsageFileFacts {
        imports,
        callsites,
        forwards: loaders.forwards,
        loader_gaps: loaders.gaps,
    }
}

pub fn run_usages(
    root: &Path,
    config_path: Option<&Path>,
    target: &str,
    scan_targets: &[String],
    include: &UsagesInclude,
) -> Result<UsagesReport> {
    run_usages_with_tsconfig(root, config_path, None, target, scan_targets, include)
}

/// [`run_usages`] with one tsconfig forced for every importing file.
pub fn run_usages_with_tsconfig(
    root: &Path,
    config_path: Option<&Path>,
    tsconfig: Option<&Path>,
    target: &str,
    scan_targets: &[String],
    include: &UsagesInclude,
) -> Result<UsagesReport> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let snapshot = Arc::new(crate::codebase::ts_source::VisiblePathSnapshot::new(&root));
    let visible_paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let session = super::run::seeded_session(&root, &snapshot);
    let file_config = super::run::project_config(&session, &root, config_path, &visible_paths)?;
    run_usages_from_visible(
        &root,
        target,
        scan_targets,
        include,
        &file_config,
        &visible_paths,
        Some(&sources),
        &session,
        tsconfig,
    )
}

include!("usages_scan.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod lazy_tests;
