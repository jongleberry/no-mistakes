use std::fs::File;
use std::io;
use std::path::Path;

pub(crate) fn rename_no_replace_impl(from: &Path, to: &Path) -> io::Result<bool> {
    no_mistakes_invocation::platform::fs::rename_no_replace(from, to)
}

pub(crate) fn acquire_planning_artifact_lock_impl(path: &Path) -> io::Result<File> {
    no_mistakes_invocation::platform::fs::acquire_planning_artifact_lock(path)
}

fn unlock_planning_artifact_lock_impl(file: &File) -> io::Result<()> {
    no_mistakes_invocation::platform::fs::unlock_planning_artifact_lock(file)
}

mod tasks;
pub use tasks::{
    AcquirePlanningArtifactLockTask, ReleasePlanningArtifactLockTask, RenameNoReplaceTask,
};

#[cfg(test)]
mod tests;
