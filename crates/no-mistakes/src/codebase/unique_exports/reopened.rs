//! A `unique-exports` application's own `include` reopens the skipped folders it
//! names. Another rule's `include` puts a file in the shared inventory, but
//! never in this rule's scope.

use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// `project_roots` plus the folders `include` names, under the repository root
/// and under each project root.
pub(super) fn roots_with_own_include(
    root: &Path,
    project_roots: &[PathBuf],
    include: &[String],
    skip: &[String],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    let mut roots = project_roots.to_vec();
    for base in std::iter::once(root).chain(project_roots.iter().map(PathBuf::as_path)) {
        for include in include {
            crate::check_discovery::preserved_roots::push_include_preserved_roots_from_files(
                &mut roots, root, base, include, skip, files,
            );
        }
    }
    roots
}

/// The files of `application` that only its `include` brings into scope, so
/// the shared parse also collects their symbols.
pub(crate) fn files_reopened_by_own_include(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    use crate::codebase::rules::{file_allowed_by_roots_and_skip, skip_dir_set, target_roots};
    if application.include.is_empty() {
        return Ok(Vec::new());
    }
    let targets = target_roots(root, config, application);
    let reopened = roots_with_own_include(
        root,
        &targets,
        &application.include,
        &config.filesystem.skip_directories,
        files,
    );
    let skip = skip_dir_set(config);
    let filter = RulePathFilter::new(root, config, application)?;
    Ok(files
        .iter()
        .filter(|path| {
            !file_allowed_by_roots_and_skip(root, &skip, path, &targets)
                && file_allowed_by_roots_and_skip(root, &skip, path, &reopened)
                && filter.is_match(path)
        })
        .cloned()
        .collect())
}
