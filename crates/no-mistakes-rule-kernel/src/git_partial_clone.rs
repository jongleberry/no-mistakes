//! Detects partial Git clones and prints one stderr note before `--base`
//! operations that may trigger lazy object downloads from a promisor remote.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub const PARTIAL_CLONE_STDERR_NOTE: &str =
    "note: partial Git clone; Git may download missing objects from the remote";

/// Prints [`PARTIAL_CLONE_STDERR_NOTE`] to stderr when `root` sits inside a
/// partial Git clone. Propagates invocation deadline timeouts; other probe
/// errors return `Ok(())` so the caller's real Git command reports them.
pub fn warn_if_partial_clone(root: &Path) -> std::io::Result<()> {
    if is_partial_clone(root)? {
        crate::diagnostics::print_stderr(format_args!("{PARTIAL_CLONE_STDERR_NOTE}"));
    }
    Ok(())
}

/// Returns `true` when `root`'s local repository config enables a promisor
/// remote or `extensions.partialclone`. Uses one local `git config` read.
pub fn is_partial_clone(root: &Path) -> std::io::Result<bool> {
    let mut command = Command::new("git");
    command
        .args([
            "config",
            "--local",
            "--includes",
            "-z",
            "--get-regexp",
            r"^remote\..*\.promisor$|^extensions\.partialclone$",
        ])
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE");
    match no_mistakes_invocation::command_output(&mut command) {
        Ok(output) => Ok(output.status.success() && parse_partial_clone_config(&output.stdout)),
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => Err(error),
        Err(_) => Ok(false),
    }
}

fn parse_partial_clone_config(bytes: &[u8]) -> bool {
    let mut active_by_key: BTreeMap<String, bool> = BTreeMap::new();
    for entry in bytes.split(|byte| *byte == b'\0') {
        if entry.is_empty() {
            continue;
        }
        let split = entry.iter().position(|byte| *byte == b'\n');
        let (key_bytes, val_bytes) = match split {
            Some(index) => (&entry[..index], Some(&entry[index + 1..])),
            None => (entry, None),
        };
        let key = String::from_utf8_lossy(key_bytes).to_ascii_lowercase();
        let active = if key == "extensions.partialclone" {
            val_bytes.is_some_and(|val| !String::from_utf8_lossy(val).trim().is_empty())
        } else if is_promisor_key(&key) {
            val_bytes.is_none_or(|val| parse_git_bool(&String::from_utf8_lossy(val)))
        } else {
            continue;
        };
        active_by_key.insert(key, active);
    }
    active_by_key.values().any(|active| *active)
}

fn is_promisor_key(lowercase_key: &str) -> bool {
    lowercase_key.starts_with("remote.") && lowercase_key.ends_with(".promisor")
}

fn parse_git_bool(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("true")
        || trimmed.eq_ignore_ascii_case("yes")
        || trimmed.eq_ignore_ascii_case("on")
    {
        return true;
    }
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed.eq_ignore_ascii_case("no")
        || trimmed.eq_ignore_ascii_case("off")
    {
        return false;
    }
    trimmed.parse::<i64>().is_ok_and(|number| number != 0)
}

#[cfg(test)]
mod tests;
