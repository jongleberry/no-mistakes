//! A command that a launcher starts in a folder of its own.

use super::cd::resolve_cd_path;
use super::{paths, visit, ScanState, ScriptHit, WorkingDir};
use crate::download_integrity::words::{self, Command};

/// Inspects a command from the folder that `env -C` or `sudo -D` starts it in.
pub(super) fn inspect(
    name: &str,
    command: &Command,
    at: usize,
    dir: &WorkingDir,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    let mut moved = dir.clone();
    for (word, folder) in words::command_folders(&command.words) {
        moved = if paths::is_dynamic_word(word, command.dynamic) {
            WorkingDir::Dynamic(folder.to_string())
        } else {
            resolve_cd_path(&moved, folder)
        };
    }
    visit::inspect_invocation(name, command, at, &moved, state, hits);
}
