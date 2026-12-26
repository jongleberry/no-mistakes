use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use no_mistakes::cli::{resolve_root, Format};
use no_mistakes::swift_api::{
    analyze_project, SwiftImportersReport, SwiftTestTargetsReport, SwiftWarning,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args)]
pub(crate) struct SwiftArgs {
    /// Project root directory.
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    /// Path to a no-mistakes config file (defaults to discovery from root).
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Output format: json, yml, md, paths, human.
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
    command: SwiftCommand,
}

#[derive(Subcommand)]
enum SwiftCommand {
    /// Swift files that import or reference the given Swift file.
    Importers {
        /// The Swift source file, relative to the root.
        file: String,
    },
    /// SwiftPM and Xcode test targets that transitively cover the given Swift file.
    TestTargets {
        /// The Swift source file, relative to the root.
        file: String,
    },
}

pub(crate) fn run(args: SwiftArgs) -> Result<ExitCode> {
    let base = std::env::current_dir().context("cwd must be accessible")?;
    let root = resolve_root(&args.root, &base);
    let format = if args.json { Format::Json } else { args.format };
    let report = analyze_project(&root, args.config.as_deref())?;

    match &args.command {
        SwiftCommand::Importers { file } => {
            report.validate_query_file(file)?;
            print_importers(&report.importers_report(file), format)?;
        }
        SwiftCommand::TestTargets { file } => {
            report.validate_query_file(file)?;
            print_test_targets(&report.test_targets_report(file), format)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_importers(report: &SwiftImportersReport, format: Format) -> Result<()> {
    match format {
        Format::Json => println!("{}", serde_json::to_string(report)?),
        Format::Yml => println!("{}", serde_yaml::to_string(report)?),
        Format::Md => {
            println!("# Importers");
            for row in &report.importers {
                println!("- `{}` (depth {})", row.file, row.depth);
            }
            print_md_warnings(&report.warnings);
        }
        Format::Paths => {
            for row in &report.importers {
                println!("{}", row.file);
            }
            print_stderr_warnings(&report.warnings);
        }
        Format::Human => {
            for row in &report.importers {
                println!("{} (depth {})", row.file, row.depth);
            }
            print_human_warnings(&report.warnings);
        }
    }
    Ok(())
}

fn print_test_targets(report: &SwiftTestTargetsReport, format: Format) -> Result<()> {
    match format {
        Format::Json => println!("{}", serde_json::to_string(report)?),
        Format::Yml => println!("{}", serde_yaml::to_string(report)?),
        Format::Md => {
            println!("# Covering test targets");
            for row in &report.test_targets {
                println!("- `{}` (`{}`)", row.target, row.package);
            }
            print_md_warnings(&report.warnings);
        }
        Format::Paths => {
            for row in &report.test_targets {
                println!("{}", row.package);
            }
            print_stderr_warnings(&report.warnings);
        }
        Format::Human => {
            for row in &report.test_targets {
                println!("{} ({}): {}", row.target, row.package, row.command);
            }
            print_human_warnings(&report.warnings);
        }
    }
    Ok(())
}

fn print_md_warnings(warnings: &[SwiftWarning]) {
    if warnings.is_empty() {
        return;
    }
    println!("\n## Warnings");
    for warning in warnings {
        println!(
            "- `{}` (`{}`): {}",
            warning.r#type,
            warning.location(),
            warning.message
        );
    }
}

fn print_human_warnings(warnings: &[SwiftWarning]) {
    for warning in warnings {
        println!(
            "warning [{}] {}: {}",
            warning.r#type,
            warning.location(),
            warning.message
        );
    }
}

fn print_stderr_warnings(warnings: &[SwiftWarning]) {
    for warning in warnings {
        eprintln!(
            "warning [{}] {}: {}",
            warning.r#type,
            warning.location(),
            warning.message
        );
    }
}
