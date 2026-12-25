use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use no_mistakes::cli::{print_json, resolve_root, warn_incomplete_files, Format};
use no_mistakes::react_traits;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args, Debug)]
pub(crate) struct ReactArgs {
    #[arg(long, default_value = ".", global = true)]
    pub(crate) root: PathBuf,
    #[arg(long, global = true)]
    pub(crate) config: Option<PathBuf>,
    /// Output format: json, yml, md, paths, human.
    #[arg(
        long,
        value_enum,
        default_value = "human",
        global = true,
        conflicts_with = "json"
    )]
    pub(crate) format: Format,
    /// Shorthand for --format json.
    #[arg(long, global = true, conflicts_with = "format")]
    pub(crate) json: bool,
    #[command(subcommand)]
    pub(crate) command: ReactCommand,
}

#[derive(Subcommand, Debug)]
pub(crate) enum ReactCommand {
    /// Analyze component traits and print results.
    Analyze {
        /// Component files or globs: root-relative, starting with `./`, or absolute.
        targets: Vec<String>,
    },
    /// Check for violations (e.g. assert-no-fetch).
    Check {
        /// Component files or globs: root-relative, starting with `./`, or absolute.
        targets: Vec<String>,
        #[arg(long)]
        assert_no_fetch: bool,
    },
    /// Find JSX callsites, props, stories/tests, and prop types for a component.
    Usages {
        #[arg(help = "Target component: path/to/component.tsx or path/to/component.tsx#Symbol")]
        target: String,
        /// Files or globs that limit which files are scanned for callsites:
        /// root-relative, starting with `./`, or absolute.
        #[arg(long)]
        scan: Vec<String>,
        /// Sections to include: comma-separated subset of stories,tests,props (default: all).
        #[arg(long)]
        include: Option<String>,
    },
}

pub(crate) fn run(args: ReactArgs) -> Result<ExitCode> {
    let ReactArgs {
        root,
        config,
        format,
        json,
        command,
    } = args;
    let effective_format = if json { Format::Json } else { format };
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = resolve_root(&root, &cwd);
    match &command {
        ReactCommand::Analyze { targets } => {
            let reported = react_traits::run_analyze(&root, config.as_deref(), targets, None)?;
            let results = reported.components();
            match effective_format {
                Format::Json => {
                    print_json(results);
                }
                Format::Yml => {
                    println!("{}", no_mistakes::cli::yaml_string(results));
                }
                Format::Md => react_traits::print_results_md(results),
                Format::Paths => {
                    for r in results {
                        println!("{}", r.file);
                    }
                }
                Format::Human => {
                    react_traits::print_results(results, 0);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        ReactCommand::Check {
            targets,
            assert_no_fetch,
        } => {
            let reported =
                react_traits::run_check(&root, config.as_deref(), targets, *assert_no_fetch)?;
            Ok(print_check(&reported, effective_format))
        }
        ReactCommand::Usages {
            target,
            scan,
            include,
        } => {
            let include = react_traits::UsagesInclude::parse(include.as_deref())?;
            let report =
                react_traits::run_usages(&root, config.as_deref(), target, scan, &include)?;
            warn_incomplete_files(&report.incomplete_files, "its callsites are missing");
            match effective_format {
                Format::Json => {
                    print_json(&report);
                }
                Format::Yml => {
                    println!("{}", no_mistakes::cli::yaml_string(&report));
                }
                Format::Md => react_traits::print_usages_md(&report),
                Format::Paths => {
                    for path in usages_paths(&report) {
                        println!("{path}");
                    }
                }
                Format::Human => react_traits::print_usages(&report),
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_check(
    reported: &react_traits::Reported<react_traits::Violation>,
    format: Format,
) -> ExitCode {
    let violations = reported.findings();
    // Exit 2 also with findings: a file that was asked for is not judged.
    let exit = match (reported.unread_targets.is_empty(), violations.is_empty()) {
        (false, _) => 2,
        (true, false) => 1,
        (true, true) => 0,
    };
    // No empty list beside exit 2: it would read as a checked, clean target.
    if violations.is_empty() && exit == 2 {
        return ExitCode::from(exit);
    }
    match format {
        Format::Json => print_json(&violations),
        Format::Yml => println!("{}", no_mistakes::cli::yaml_string(&violations)),
        // Markdown stays silent on an empty list: its printer always emits a
        // heading, which would report a violation section with no violations.
        Format::Md if violations.is_empty() => {}
        Format::Md => react_traits::print_violations_md(violations),
        Format::Paths => {
            for violation in violations {
                println!("{}", violation.file);
            }
        }
        Format::Human => react_traits::print_violations(violations),
    }
    ExitCode::from(exit)
}

/// Deduplicated, sorted union of callsite and importer file paths for
/// `--format paths` command substitution.
fn usages_paths(report: &react_traits::UsagesReport) -> Vec<String> {
    let mut paths: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for callsite in &report.callsites {
        paths.insert(callsite.file.clone());
    }
    for files in [&report.stories, &report.tests].into_iter().flatten() {
        paths.extend(files.iter().cloned());
    }
    paths.into_iter().collect()
}
