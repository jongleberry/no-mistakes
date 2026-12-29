//! Tests that no project matches, but that a Vitest config can own because its `root`
//! was not read: the real root can be any folder of the repository.
use super::filters::{compile_any_folder_filter, runner_candidate_filter};
use crate::integration_tests::types::ConfigProject;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The projects, by index, that can own each such test. A test of another project
/// stays with that project, and so does a `reserved` test of another runner.
pub(super) fn owners(
    root: &Path,
    files: &[PathBuf],
    projects: &[ConfigProject],
    reserved: impl FnOnce() -> BTreeSet<PathBuf>,
) -> Result<BTreeMap<PathBuf, Vec<usize>>> {
    let mut possible = Vec::new();
    for (index, project) in projects.iter().enumerate() {
        if let Some(filter) = compile_any_folder_filter(project)? {
            possible.push((index, filter));
        }
    }
    if possible.is_empty() {
        return Ok(BTreeMap::new());
    }
    let matching = projects
        .iter()
        .map(|project| runner_candidate_filter(super::TestRunner::Vitest, project))
        .collect::<Result<Vec<_>>>()?;
    let reserved = reserved();
    let mut owners = BTreeMap::new();
    for path in files.iter().filter(|path| !reserved.contains(*path)) {
        let rel = crate::codebase::ts_source::relative_slash_path(root, path);
        let found = possible
            .iter()
            .filter(|(_, filter)| filter.is_match(&rel))
            .map(|(index, _)| *index)
            .collect::<Vec<_>>();
        if !found.is_empty() && !matching.iter().any(|filter| filter.is_match(&rel)) {
            owners.insert(path.clone(), found);
        }
    }
    Ok(owners)
}
