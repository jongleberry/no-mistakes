use super::api::{analyze, budgets, DynamodbAnalyzeOptions, DynamodbBudgetsApiOptions};
use anyhow::Result;
use no_mistakes_core::cli::Format;
use no_mistakes_core::dynamodb::{DynamodbArgs, DynamodbCommand};
use std::process::ExitCode;

pub(super) fn run(args: DynamodbArgs) -> Result<ExitCode> {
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
