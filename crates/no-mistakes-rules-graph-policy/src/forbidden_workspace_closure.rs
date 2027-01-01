use anyhow::Result;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod alias;
mod cargo;
mod catalog;
mod lockfile;
mod manifest;
pub(crate) mod options;
mod scan;
mod selection;
mod traversal;
mod workspace;

pub const RULE_ID: &str = "forbidden-workspace-closure";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dependency {
    name: String,
    resolved_name: Option<String>,
    workspace_name: Option<String>,
    field: String,
}

#[derive(Debug, Clone)]
pub(super) struct PackageNode {
    manifest: PathBuf,
    deps: Vec<Dependency>,
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let lockfile_importers =
        lockfile::LockfileImporterCache::with_observer(sources.observer().cloned());
    let selections = selection::SelectionCache::default();
    no_mistakes_core::codebase::rules::selected_files::run_parallel_rule_applications(
        config,
        RULE_ID,
        &|rule| {
            let opts: options::Options = rule.try_rule_options()?;
            let target_roots = no_mistakes_core::codebase::rules::target_roots(root, config, rule);
            let skip = no_mistakes_core::codebase::rules::skip_dir_set(config);
            let mut discovery_roots = vec![root.to_path_buf()];
            discovery_roots.extend(target_roots.iter().cloned());
            discovery_roots.sort();
            discovery_roots.dedup();
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|p| {
                    no_mistakes_core::codebase::rules::file_allowed_by_roots_and_skip(
                        root,
                        &skip,
                        p,
                        &discovery_roots,
                    )
                })
                .cloned()
                .collect();
            let source_filter =
                no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
                    root, config, rule,
                )?;
            let anchor = ConfigAnchor::resolve(root, config, Some(sources), rule);
            scan::scan_with_sources(
                root,
                &target_roots,
                &files,
                scan::ScanInput {
                    opts: &opts,
                    source_filter: &source_filter,
                    sources,
                    preparation: (&lockfile_importers, &selections),
                    anchor: &anchor,
                },
            )
        },
    )
}

include!("forbidden_workspace_closure/test_mods.rs");
