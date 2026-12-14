use anyhow::Result;
use clap::{Args, Subcommand};
use no_mistakes::cli::Format;
use no_mistakes::dynamodb_api::{analyze, DynamodbAnalyzeOptions};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args)]
pub(crate) struct DynamodbArgs {
    /// Project root directory.
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    /// Output format: json or human.
    #[arg(
        long,
        value_enum,
        default_value = "human",
        global = true,
        conflicts_with = "json"
    )]
    format: Format,
    /// Alias for --format json; cannot be combined with --format.
    #[arg(long, global = true, conflicts_with = "format")]
    json: bool,
    #[command(subcommand)]
    command: DynamodbCommand,
}

#[derive(Subcommand)]
enum DynamodbCommand {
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
}

pub(crate) fn run(args: DynamodbArgs) -> Result<ExitCode> {
    let format = if args.json { Format::Json } else { args.format };
    match args.command {
        DynamodbCommand::Analyze {
            include,
            exclude,
            custom_wrappers,
        } => {
            let report = analyze(&DynamodbAnalyzeOptions {
                root: Some(args.root),
                include,
                exclude,
                custom_wrappers,
            })?;
            match format {
                Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
                Format::Yml => println!("{}", serde_yaml::to_string(&report)?),
                Format::Paths => {
                    for file in &report.files {
                        println!("{}", file.file);
                    }
                }
                Format::Human | Format::Md => {
                    println!(
                        "DynamoDB operations: {} across {} file(s)",
                        report.operations_count,
                        report.files.len()
                    );
                    for file in &report.files {
                        for op in &file.operations {
                            println!(
                                "  {}:{} {:?} table={:?}",
                                op.file, op.line, op.operation, op.table
                            );
                        }
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
