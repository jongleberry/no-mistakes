use super::closure::only_or_all;
use super::FamilyPathScope;
use crate::codebase::rules::include_reopen::{
    file_allowed_by_roots_skip_or_include, include_reopened_roots,
};
use crate::codebase::rules::path_filter::filter_rule_files;
use crate::codebase::rules::{selected_rule_files, skip_dir_set, target_roots};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::unique_exports::RULE_ID as UNIQUE_EXPORTS;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn from_rule_ids(
    root: &Path,
    files: &[PathBuf],
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<FamilyPathScope> {
    let mut matched = BTreeSet::new();
    let mut any = false;
    for rule_id in rule_ids {
        for application in config.rule_applications(rule_id) {
            any = true;
            for path in selected_rule_files(root, config, application, files)? {
                matched.insert(normalize_path(&path));
            }
        }
    }
    if !any {
        return Ok(FamilyPathScope::All);
    }
    Ok(only_or_all(matched, files.len()))
}

/// Add the files that a `unique-exports` entry's own `include` reopens inside
/// skipped folders, so that the analyzed files and the symbol facts agree.
pub(super) fn with_unique_exports_reopened(
    root: &Path,
    files: &[PathBuf],
    config: &NoMistakesConfig,
    seeds: FamilyPathScope,
) -> Result<FamilyPathScope> {
    let FamilyPathScope::Only(paths) = seeds else {
        return Ok(seeds);
    };
    let mut matched = Arc::unwrap_or_clone(paths);
    let skip_directories = &config.filesystem.skip_directories;
    let skip = skip_dir_set(config);
    for application in config.rule_applications(UNIQUE_EXPORTS) {
        let targets = target_roots(root, config, application);
        let reopened = include_reopened_roots(
            root,
            skip_directories,
            &application.include,
            &targets,
            files,
        );
        let selected: Vec<PathBuf> = files
            .iter()
            .filter(|path| {
                file_allowed_by_roots_skip_or_include(root, &skip, path, &targets, &reopened)
            })
            .cloned()
            .collect();
        for path in filter_rule_files(root, config, application, &selected)? {
            matched.insert(normalize_path(&path));
        }
    }
    Ok(only_or_all(matched, files.len()))
}
