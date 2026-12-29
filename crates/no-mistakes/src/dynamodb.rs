use anyhow::Result;
use clap::{Args, Subcommand};
use no_mistakes::cli::Format;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args)]
pub struct DynamodbArgs {
    /// Project root directory.
    #[arg(long, default_value = ".", global = true)]
    pub root: PathBuf,
    /// Output format: json or human.
    #[arg(
        long,
        value_enum,
        default_value = "human",
        global = true,
        conflicts_with = "json"
    )]
    pub format: Format,
    /// Alias for --format json; cannot be combined with --format.
    #[arg(long, global = true, conflicts_with = "format")]
    pub json: bool,
    #[command(subcommand)]
    pub command: DynamodbCommand,
}

#[derive(Subcommand)]
pub enum DynamodbCommand {
    /// Extract normalized DynamoDB SDK operations across Rust and TypeScript files.
    Analyze {
        /// Restrict analysis to files matching these globs.
        #[arg(long = "include")]
        include: Vec<String>,
        /// Exclude files matching these globs.
        #[arg(long = "exclude")]
        exclude: Vec<String>,
        /// Additional local wrapper names to treat as DynamoDB entrypoints.
        #[arg(long = "custom-wrapper")]
        custom_wrappers: Vec<String>,
    },
    /// Check sanitized DynamoDB runtime/synthetic metrics against cost and contention budgets.
    Budgets {
        /// Sanitized JSON or YAML metrics file path(s).
        #[arg(long = "metrics")]
        metrics_paths: Vec<PathBuf>,
        /// Optional YAML/JSON budget policy configuration file.
        #[arg(long = "budget-config")]
        budget_config: Option<PathBuf>,
    },
}

pub(crate) fn run(args: DynamodbArgs) -> Result<ExitCode> {
    (crate::codebase::rules::rule_set::dynamodb().run_cli)(args)
}
