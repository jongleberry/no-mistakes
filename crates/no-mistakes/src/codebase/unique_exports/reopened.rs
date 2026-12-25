//! Which skipped folders a `unique-exports` application reads. Its own
//! `include` reopens the folders it names. Another rule's `include` puts a file
//! in the shared inventory, but never in this rule's scope.

use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_source::{roots_with_own_include, RuleSkipEntries};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The files of the shared inventory that `skipDirectories` leaves to the
/// application. Name entries (and built-in folders) stay shut unless a project
/// root or the literal part of `include` reaches into them.
pub(super) fn files_in_scope(
    root: &Path,
    include: &[String],
    project_roots: &[PathBuf],
    skip: &[String],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    let names: std::collections::HashSet<&str> = skip
        .iter()
        .map(|entry| entry.trim_end_matches('/'))
        .filter(|entry| !entry.contains('/'))
        .collect();
    let scope_roots = roots_with_own_include(root, project_roots, include, skip, files);
    let skipped = RuleSkipEntries::new(root, include, project_roots, skip, files);
    files
        .iter()
        .filter(|path| {
            crate::codebase::rules::file_allowed_by_roots_and_skip(root, &names, path, &scope_roots)
                && !skipped.skips(path)
        })
        .cloned()
        .collect()
}

/// The files an `application` with an `include` reads, so the shared parse also
/// collects symbols for those in skipped folders.
pub(crate) fn files_read_through_own_include(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    if application.include.is_empty() {
        return Ok(Vec::new());
    }
    let targets = crate::codebase::rules::target_roots(root, config, application);
    let filter = RulePathFilter::new(root, config, application)?;
    let mut read = files_in_scope(
        root,
        &application.include,
        &targets,
        &config.filesystem.skip_directories,
        files,
    );
    read.retain(|path| filter.is_match(path));
    Ok(read)
}
