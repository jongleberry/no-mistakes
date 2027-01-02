use crate::cli::Format;
use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct ImpactedChecksArgs {
    /// Changed file path(s), relative to `--root` (or absolute).
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Project root directory.
    #[arg(long, default_value = ".")]
    pub root: PathBuf,
    /// Path to config file.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Path to tsconfig.json for alias resolution.
    #[arg(long)]
    pub tsconfig: Option<PathBuf>,
    /// Git base commit/branch to diff against.
    #[arg(long)]
    pub base: Option<String>,
    /// Git head commit/branch (defaults to HEAD).
    #[arg(long, requires = "base")]
    pub head: Option<String>,
    /// Specific changed file path. Can be repeated.
    #[arg(long = "changed-file")]
    pub changed_file: Vec<PathBuf>,
    /// Path to a file listing changed files (one per line).
    #[arg(long = "changed-files")]
    pub changed_files: Option<PathBuf>,
    /// Path to a unified diff file.
    #[arg(long, conflicts_with_all = ["diff_stdin", "diff_command"])]
    pub diff: Option<PathBuf>,
    /// Read unified diff from stdin.
    #[arg(long, default_value_t = false, conflicts_with_all = ["diff", "diff_command"])]
    pub diff_stdin: bool,
    /// Run a command and parse its stdout as a unified diff.
    #[arg(long = "diff-command", conflicts_with_all = ["diff", "diff_stdin"])]
    pub diff_command: Option<String>,
    /// Inline unified diff content (programmatic/N-API only).
    #[arg(skip)]
    pub diff_content: Option<String>,
    /// Output format: json, md, yml, paths, human.
    #[arg(long, value_enum, conflicts_with = "json")]
    pub format: Option<Format>,
    /// Shorthand for --format json.
    #[arg(long, default_value_t = false, conflicts_with = "format")]
    pub json: bool,
    /// List every file in planner warnings instead of previewing five.
    #[arg(long)]
    pub full_warning_files: bool,
    /// Test plan environment name from config.
    #[arg(long, default_value = "pre-push")]
    pub environment: String,
    /// Return configured generic commands only; skip test-framework discovery and selection.
    #[arg(long, default_value_t = false)]
    pub generic_only: bool,
    /// Skip `always: true` commands from `checks.commands`.
    #[arg(long = "skip-always", default_value_t = false)]
    pub skip_always: bool,
    /// Legacy programmatic timing switch. CLI timing flags are root-global.
    #[arg(skip)]
    pub timings: bool,
    /// Explain a successful empty result on stderr.
    #[arg(long, default_value_t = false)]
    pub diagnose_empty: bool,
    /// Angular configuration(s), comma separated, that `ng test` runs with.
    #[arg(long = "configuration")]
    pub configuration: Option<String>,
}
