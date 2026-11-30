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
];
pub(super) const TSX_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print"];
pub(super) const SUBCMD_VAL_FLAGS: &[&str] = &["--cwd", "--config", "-c", "--env-file"];
