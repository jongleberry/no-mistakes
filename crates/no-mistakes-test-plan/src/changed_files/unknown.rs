use anyhow::Result;
use no_mistakes_core::codebase::missing_paths::unknown_paths;
use no_mistakes_core::tests::Warning;
use std::path::{Path, PathBuf};

/// Warn about each file the caller named that is neither on disk nor known to
/// Git. `explained` holds the files that a diff reports.
pub(super) fn unknown_file_warnings(
    root: &Path,
    named: &[PathBuf],
    explained: &[&[PathBuf]],
    base: Option<&str>,
) -> Result<Vec<Warning>> {
    let is_explained = |file: &PathBuf| explained.iter().any(|files| files.contains(file));
    let candidates = named.iter().filter(|file| !is_explained(file)).cloned();
    let unknown = unknown_paths(root, candidates, base)?;
    let warnings = named.iter().filter(|file| unknown.contains(*file));
    Ok(warnings
        .map(|file| {
            Warning::unknown_path(
                no_mistakes_core::codebase::ts_source::relative_slash_path(root, file),
                "path missing from disk and Git inputs. Results may be incomplete. \
                 Check the spelling or, for a rename, pass the new path or the diff containing the rename.",
            )
        })
        .collect())
}
