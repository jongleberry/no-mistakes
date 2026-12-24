use crate::download_integrity::words::Word;

pub(super) const SHELL_VAL_FLAGS: &[&str] = &["-o", "+o", "-O", "+O", "--rcfile", "--init-file"];
pub(super) const RUBY_VAL_FLAGS: &[&str] = &["-I", "-r", "-E"];
pub(super) const PERL_VAL_FLAGS: &[&str] = &["-I", "-M", "-m"];
pub(super) const PYTHON_VAL_FLAGS: &[&str] = &["-W", "-X", "--check-hash-based-pycs"];
pub(super) const SHELL_INLINE_FLAGS: &[&str] = &["-c", "--command"];
pub(super) const NODE_VAL_FLAGS: &[&str] = &[
    "-r",
    "--require",
    "--import",
    "--loader",
    "--env-file",
    "--env-file-if-exists",
    "--conditions",
    "-C",
    "--test-reporter",
    "--title",
];
pub(super) const NODE_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print", "-c", "--check"];
pub(super) const TSX_VAL_FLAGS: &[&str] = &[
    "--tsconfig",
    "-P",
    "--project",
    "--env-file",
    "-r",
    "--require",
];
pub(super) const TS_NODE_VAL_FLAGS: &[&str] = &[
    "--tsconfig",
    "--env-file",
    "-P",
    "--project",
    "-r",
    "--require",
    "-C",
    "--compiler",
    "-O",
    "--compilerOptions",
    "--compiler-options",
    "-I",
    "--ignore",
    "-D",
    "--ignoreDiagnostics",
    "--ignore-diagnostics",
    "--scopeDir",
    "--scope-dir",
    "--transpiler",
    "--experimentalSpecifierResolution",
    "--experimental-specifier-resolution",
];
pub(super) const TSX_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print"];
pub(super) const SUBCMD_VAL_FLAGS: &[&str] = &["--cwd", "--config", "-c", "--env-file"];

/// The number of words a flag takes when it makes `runner` run the command in
/// workspace packages instead of the current directory. pnpm's `-w` selects the
/// workspace root, so it is not one of them.
pub(super) fn workspace_flag(runner: &str, text: &str) -> Option<usize> {
    let (separate, alone): (&[&str], &[&str]) = match runner {
        "pnpm" => (&["-F", "--filter", "--filter-prod"], &["-r", "--recursive"]),
        "npm" => (&["-w", "--workspace"], &["-ws", "--workspaces"]),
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
