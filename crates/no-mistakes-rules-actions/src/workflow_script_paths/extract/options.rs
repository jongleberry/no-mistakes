use super::ScriptArg;
use crate::download_integrity::words::Word;

pub(super) const SUBCMD_VAL_FLAGS: &[&str] = &[
    "--cwd",
    "--config",
    "-c",
    "--env-file",
    "--import-map",
    "--importmap",
];

/// The number of words a flag takes when it makes `runner` run the command in
/// workspace packages instead of the current directory. pnpm's `-w` selects the
/// workspace root, so it is not one of them.
pub(super) fn workspace_flag(runner: &str, text: &str) -> Option<usize> {
    let (separate, alone): (&[&str], &[&str]) = match runner {
        "pnpm" => (&["-F", "--filter", "--filter-prod"], &["-r", "--recursive"]),
        "npm" | "npx" => (&["-w", "--workspace"], &["-ws", "--workspaces"]),
        _ => return None,
    };
    if separate.contains(&text) {
        return Some(2);
    }
    let attached = text.split_once('=').is_some_and(|(flag, value)| {
        flag.starts_with("--") && separate.contains(&flag) && !value.is_empty()
    });
    (attached || alone.contains(&text)).then_some(1)
}

/// A command after a workspace `flag` runs in the directory of each selected
/// package, so its script has no known path. A word such as `build` in `bun run
/// build` names a task there, not a file.
pub(super) fn in_workspace_packages<'a>(
    flag: Option<&'a Word>,
    script: ScriptArg<'a>,
) -> ScriptArg<'a> {
    let path = |word: &Word| word.text.contains(['/', '.']);
    let has_path = match &script {
        ScriptArg::Path(word) => path(word),
        ScriptArg::BunPath(first, _, additional, _) => {
            path(first) || additional.iter().any(|word| path(word))
        }
        _ => false,
    };
    match flag {
        Some(flag) if has_path => ScriptArg::DirectoryFlag(flag),
        _ => script,
    }
}

pub(super) fn directory_flag(text: &str, allow_pkg_flags: bool) -> bool {
    matches!(text, "--dir" | "--cwd")
        || text.starts_with("--dir=")
        || text.starts_with("--cwd=")
        || (allow_pkg_flags
            && (matches!(text, "-C" | "--prefix")
                || text.starts_with("--prefix=")
                || (text.starts_with("-C") && text.len() > 2)))
}

pub(super) fn noop_directory_flag(
    words: &[Word],
    idx: usize,
    allow_pkg_flags: bool,
) -> Option<usize> {
    let text = words.get(idx)?.text.as_str();
    if matches!(text, "--dir" | "--cwd") || (allow_pkg_flags && matches!(text, "-C" | "--prefix")) {
        let value = words.get(idx + 1)?.text.as_str();
        return (value == "." || value == "./").then_some(2);
    }
    let attached = text
        .strip_prefix("--dir=")
        .or_else(|| text.strip_prefix("--cwd="))
        .or_else(|| {
            allow_pkg_flags
                .then(|| text.strip_prefix("--prefix="))
                .flatten()
        })
        .or_else(|| {
            allow_pkg_flags
                .then(|| text.strip_prefix("-C").filter(|value| !value.is_empty()))
                .flatten()
        })?;
    (attached == "." || attached == "./").then_some(1)
}
