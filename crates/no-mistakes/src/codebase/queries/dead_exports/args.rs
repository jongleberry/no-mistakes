use crate::cli::Format;
use std::path::PathBuf;

/// `dead-exports`: check whether other files reference exports (imports and
/// re-exports count conservatively, including TS namespace imports). Exits non-zero if dead.
#[derive(clap::Parser, Debug)]
pub struct DeadExportsArgs {
    /// The source file that defines the exports (relative to --root or absolute).
    #[arg(value_name = "FILE")]
    pub file: PathBuf,

    /// Specific export names to check. Defaults to every export of the file.
    #[arg(value_name = "NAME")]
    pub names: Vec<String>,

    /// Project root (default: current working directory).
    #[arg(long, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// Path to tsconfig.json for resolving import specifiers.
    #[arg(long, value_name = "FILE")]
    pub tsconfig: Option<PathBuf>,

    /// Output format: json, yml, md, paths, human.
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<Format>,

    /// Shorthand for `--format json`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}
