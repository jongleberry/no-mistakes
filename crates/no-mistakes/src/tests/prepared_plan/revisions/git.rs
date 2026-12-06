// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/

use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub(super) enum HistoricalShowOutcome {
    Present(Arc<str>),
    NotFoundOrMissingRef,
    Failed,
}

pub(super) fn find_git_root(dir: &Path) -> Option<PathBuf> {
    let mut command = std::process::Command::new("git");
    command
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(dir);
    let output = crate::invocation::command_output(&mut command).ok()?;
    output.status.success().then(|| {
        String::from_utf8(output.stdout)
            .ok()
            .map(|value| PathBuf::from(value.trim()))
    })?
}

pub(super) fn git_ref_exists(root: &Path, revision: &str) -> bool {
    let mut command = std::process::Command::new("git");
    command
        .args(["rev-parse", "--verify", revision])
        .current_dir(root);
    crate::invocation::command_output(&mut command).is_ok_and(|output| output.status.success())
}

pub(super) fn git_show_file(root: &Path, revision: &str, relative: &str) -> HistoricalShowOutcome {
    let mut command = std::process::Command::new("git");
    command
        .args(["show", &format!("{revision}:{relative}")])
        .current_dir(root);
    crate::invocation::command_output(&mut command).map_or(
        HistoricalShowOutcome::Failed,
        |output| {
            if !output.status.success() {
                HistoricalShowOutcome::NotFoundOrMissingRef
            } else {
                String::from_utf8(output.stdout).map_or(HistoricalShowOutcome::Failed, |source| {
                    HistoricalShowOutcome::Present(Arc::from(source))
                })
            }
        },
    )
}
