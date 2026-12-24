//! Flags of script runtimes that both workflow and process-launch analysis read,
//! so a flag's value is never taken for the script.

pub const SHELL_VAL_FLAGS: &[&str] = &["-o", "+o", "-O", "+O", "--rcfile", "--init-file"];
pub const SHELL_INLINE_FLAGS: &[&str] = &["-c", "--command"];
pub const NODE_VAL_FLAGS: &[&str] = &[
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
pub const NODE_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print", "-c", "--check"];
pub const TSX_VAL_FLAGS: &[&str] = &[
    "--tsconfig",
    "-P",
    "--project",
    "--env-file",
    "-r",
    "--require",
];
pub const TSX_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print"];
pub const TS_NODE_VAL_FLAGS: &[&str] = &[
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

/// Whether the flag makes `node`, `tsx`, `ts-node` or `bun` run code given on
/// the command line instead of a file.
pub fn evaluates_code(flag: &str) -> bool {
    TSX_INLINE_FLAGS.contains(&flag) || flag == "-pe"
}
