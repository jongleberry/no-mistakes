//! Flags of script runtimes that both workflow and process-launch analysis read,
//! so a flag's value is never taken for the script.

/// Flags whose value names a module that a runtime loads and runs.
/// Process launches also count Bun's `--preload`, for Node-like runtimes and
/// test runners as well as Bun.
pub const MODULE_FLAGS: &[&str] = &[
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "--test-reporter",
];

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
    "--experimental-loader",
    "--watch-path",
    "--test-reporter-destination",
];
pub const NODE_INLINE_FLAGS: &[&str] = &["-e", "--eval", "-p", "--print", "-c", "--check"];
/// `tsx` and `ts-node` pass Node's flags on, so theirs include Node's.
pub const TSX_VAL_FLAGS: &[&str] = &[
    "--tsconfig",
    "-P",
    "--project",
    "--env-file",
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "--env-file-if-exists",
    "--conditions",
    "--test-reporter",
    "--test-reporter-destination",
    "--watch-path",
    "--title",
    "-C",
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
    "--import",
    "--loader",
    "--experimental-loader",
    "--env-file-if-exists",
    "--conditions",
    "--test-reporter",
    "--test-reporter-destination",
    "--watch-path",
    "--title",
];

pub const PYTHON_VAL_FLAGS: &[&str] = &["-W", "-X", "--check-hash-based-pycs"];
pub const RUBY_VAL_FLAGS: &[&str] = &["-I", "-r", "-E"];
pub const PERL_VAL_FLAGS: &[&str] = &["-I", "-M", "-m"];

/// Whether the flag makes `node`, `tsx`, `ts-node` or `bun` run code given on
/// the command line instead of a file.
pub fn evaluates_code(flag: &str) -> bool {
    TSX_INLINE_FLAGS.contains(&flag) || flag == "-pe"
}

/// Whether a shell flag, alone or in a cluster such as `-lc`, takes code.
pub fn shell_evaluates_code(flag: &str) -> bool {
    flag == "--command"
        || (!flag.starts_with("--") && flag.get(1..).is_some_and(|f| f.contains('c')))
}

/// Deno's flags whose value may be the next word, from its argument parser.
/// Flags that take a value only after `=` are not listed, so the script that
/// follows them is read.
pub const DENO_VAL_FLAGS: &[&str] = &[
    "-c",
    "--config",
    "--import-map",
    "--importmap",
    "--cert",
    "--location",
    "--seed",
    "--ext",
    "--lock",
    "-L",
    "--log-level",
    "--preload",
    "--import",
    "--require",
    "--conditions",
    "--host",
    "--port",
    "--include",
    "--exclude",
    "--icon",
    "-o",
    "--output",
    "--outdir",
    "-n",
    "--name",
    "--root",
    "--target",
    "--app-name",
    "--backend",
    "--engine",
    "-f",
    "--filter",
    "--reporter",
    "--junit-path",
    "-j",
    "--jobs",
    "--concurrency",
    "--retry",
    "--repeats",
    "--platform",
    "--packages",
    "--format",
    "--source-map",
    "--inspect-publish-uid",
    "--cpu-prof-dir",
    "--cpu-prof-interval",
    "--cpu-prof-name",
    "--min-dep-age",
    "--minimum-dependency-age",
];

/// Deno's flags whose value is a file it runs before the script.
pub const DENO_MODULE_FLAGS: &[&str] = &["--preload", "--import", "--require"];

/// Deno reads `--env-file` only with `=`, so a dotenv file written after a
/// space was meant as its value and is not the script.
pub fn is_deno_env_file(flag: &str, next: &str) -> bool {
    let name = next.rsplit('/').next().unwrap_or(next);
    matches!(flag, "--env-file" | "--env") && (name.starts_with(".env") || name.ends_with(".env"))
}
