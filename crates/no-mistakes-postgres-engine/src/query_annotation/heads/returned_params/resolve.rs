//! Approve every direct helper arm using the canonical resolver projection.
use super::Pending;
use crate::query_annotation::heads::host::{source_failed, FailedSqlSources, HeadHost};
use std::path::{Path, PathBuf};

pub fn project(
    files: &impl HeadHost,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
    path: &Path,
    pending: &Pending,
) -> (bool, FailedSqlSources) {
    let mut proven = true;
    let mut failed = FailedSqlSources::default();
    for (specifier, imported) in &pending.imports {
        let Some(target) = resolve(specifier, path) else {
            proven = false;
            continue;
        };
        if source_failed(files, &target) {
            failed.insert(target);
            proven = false;
            continue;
        }
        proven &= files
            .get(&target)
            .and_then(|file| file.heads)
            .is_some_and(|heads| heads.exported_returned_params.contains(imported));
    }
    (proven, failed)
}
