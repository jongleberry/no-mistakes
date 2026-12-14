use anyhow::Result;
use clap::{Args, Subcommand};
use no_mistakes::cli::Format;
use no_mistakes::dynamodb_api::{
    analyze, budgets, DynamodbAnalyzeOptions, DynamodbBudgetsApiOptions,
};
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
        DynamodbCommand::Budgets {
            metrics_paths,
            budget_config,
        } => {
            let report = budgets(&DynamodbBudgetsApiOptions {
                root: Some(args.root),
                metrics_paths,
                budget_config,
                ..Default::default()
            })?;
            render_budgets_report(&report, format);
            Ok(if report.violations.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
    }
}

fn render_budgets_report(
    report: &no_mistakes_dynamodb_engine::budgets::model::DynamodbBudgetsReport,
    format: Format,
) {
    match format {
        Format::Json => {
            if let Ok(text) = serde_json::to_string_pretty(report) {
                println!("{text}");
            }
        }
        Format::Yml => {
            if let Ok(text) = serde_yaml::to_string(report) {
                println!("{text}");
            }
        }
        Format::Paths => {
            for s in &report.scenarios {
                println!("{}", s.file);
            }
        }
        Format::Human | Format::Md => {
            println!(
                "DynamoDB budgets: {} scenario(s), {} violation(s)",
                report.scenarios.len(),
                report.violations.len()
            );
            for v in &report.violations {
                println!("  [{}] {}: {}", v.scenario, v.target, v.message);
            }
        }
    }
}
