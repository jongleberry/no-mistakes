//! `git check-ignore`: the rule behind each ignored path, from one process.

use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

pub(super) struct Rule {
    pub(super) source: String,
    pub(super) line: u32,
    pub(super) pattern: String,
}

/// The paths that are ignored, keyed as given. A tracked file is not ignored.
/// When Git cannot answer, as outside a repository, nothing is ignored; only
/// the invocation deadline is an error.
pub(super) fn ignore_rules(
    root: &Path,
    paths: &BTreeSet<Vec<u8>>,
) -> std::io::Result<FxHashMap<Vec<u8>, Rule>> {
    if paths.is_empty() {
        return Ok(FxHashMap::default());
    }
    let mut input = Vec::new();
    for path in paths {
        input.extend_from_slice(path);
        input.push(0);
    }
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(["check-ignore", "--verbose", "-z", "--stdin"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    match crate::invocation::command_output_with_input(&mut command, input) {
        Ok(output) if output.status.success() => Ok(parse(&output.stdout)),
        Err(error) if error.kind() == std::io::ErrorKind::TimedOut => Err(error),
        _ => Ok(FxHashMap::default()),
    }
}

/// Records are four NUL-ended fields: source, line, pattern, path. `--verbose`
/// also reports a path whose last matching pattern takes it back with `!`.
fn parse(output: &[u8]) -> FxHashMap<Vec<u8>, Rule> {
    let fields: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
    fields
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|record| !record[2].starts_with(b"!"))
        .filter_map(|record| {
            let rule = Rule {
                source: String::from_utf8_lossy(record[0]).into_owned(),
                line: std::str::from_utf8(record[1]).ok()?.parse().ok()?,
                pattern: String::from_utf8_lossy(record[2]).into_owned(),
            };
            Some((record[3].to_vec(), rule))
        })
        .collect()
}
