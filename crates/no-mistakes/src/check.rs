use crate::check_runner;
use anyhow::{Context, Result};
use clap::Args;
use no_mistakes::cli::{resolve_root, Format};
use std::path::PathBuf;
use std::process::ExitCode;
mod output;
mod run;
use run::run_selected_checks;

/// `check` output formats: the shared ones plus GitHub Actions annotations.
#[derive(Debug, Clone, Copy, PartialEq, clap::ValueEnum)]
pub(crate) enum CheckFormat {
    /// JSON object. Default is per command; `resolve_format` uses JSON when stdout is not a terminal.
    Json,
    /// Markdown nested bullet list.
    Md,
    /// YAML document with the same structure as JSON.
    Yml,
    /// One relative path per line (for shell `$()` substitution).
    Paths,
    /// Indented tree. Default is per command; `resolve_format` uses this on a terminal.
    Human,
    /// One `::error`/`::warning` workflow command per finding.
    Github,
}

impl CheckFormat {
    fn shared(self) -> Option<Format> {
        match self {
            Self::Json => Some(Format::Json),
            Self::Md => Some(Format::Md),
            Self::Yml => Some(Format::Yml),
            Self::Paths => Some(Format::Paths),
            Self::Human => Some(Format::Human),
            Self::Github => None,
        }
    }
}

#[derive(Args, Debug)]
pub(crate) struct CheckArgs {
    /// Project root directory.
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    /// Path to config file.
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    /// Path to tsconfig.json for queue import alias resolution.
    #[arg(long, global = true)]
    tsconfig: Option<PathBuf>,
    /// Override repository and per-rule analysis effort.
    #[arg(long, value_enum)]
    pub(crate) effort: Option<no_mistakes::config::v2::Effort>,
    /// Run only configured rules matching a selector (rule ID, `group:<name>`, or `requires:schemaCatalogPath`). Repeatable.
    #[arg(long = "only", value_name = "SELECTOR")]
    pub(crate) only: Vec<String>,
    /// Skip configured rules matching a selector (rule ID, `group:<name>`, or `requires:schemaCatalogPath`). Repeatable; wins over `--only`.
    #[arg(long = "skip", value_name = "SELECTOR")]
    pub(crate) skip: Vec<String>,
    /// Output format: json, yml, md, paths, human, github.
    #[arg(
        long,
        value_enum,
        default_value = "human",
        global = true,
        conflicts_with = "json"
    )]
    format: CheckFormat,
    /// Shorthand for --format json.
    #[arg(long, global = true, conflicts_with = "format")]
    json: bool,
    /// Include deterministic accounting for findings hidden by no-mistakes
    /// suppression directives. Disabled by default to preserve existing output.
    #[arg(long, global = true)]
    include_suppressed: bool,
    /// Include declared runner config deadlines; absence is not an SDK default.
    #[arg(long, global = true)]
    include_runner_config_deadlines: bool,
    /// Include per-obligation proof and residual SQL coverage in structured output.
    #[arg(long, global = true)]
    pub(crate) include_sql_verdicts: bool,
    /// Create the configured check baseline or prune stale entries.
    #[arg(long)]
    pub(crate) write_baseline: bool,
    /// Legacy programmatic timing switch. CLI timing flags are root-global.
    #[arg(skip)]
    timings: bool,
    /// Print fine-grained timing for internal hot paths to stderr (which
    /// `rules` sub-check dominates, which dependency-graph edge kind is
    /// expensive, which Playwright analysis step is slow). Implies
    /// `--timings`-level detail is not enough on its own to diagnose a
    /// regression; use this instead of a special instrumented build.
    #[arg(skip)]
    verbose_timings: bool,
}

pub(crate) fn run(args: CheckArgs) -> Result<ExitCode> {
    no_mistakes::invocation::set_timeout_phase("check");
    let _diagnostics = no_mistakes::diagnostics::LegacyDiagnosticsGuard::new(
        args.timings || args.verbose_timings,
        args.verbose_timings,
    );
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = resolve_root(&args.root, &cwd);
    let results = run_selected_checks(root, &args)?;
    record_missing_check_timings(&results);
    no_mistakes::invocation::commit_timeout()?;
    output::print_incomplete(&results);
    for warning in &results.warnings {
        no_mistakes::diagnostics::print_stderr(format_args!("{warning}"));
    }
    if results.baseline_ratchet.is_none() {
        if let Some(warning) = no_mistakes::codebase::check_facts::unproven_member_query_warning(
            results.unproven_member_query_sql,
        ) {
            no_mistakes::diagnostics::print_stderr(format_args!("{warning}"));
        }
    }

    let has_failures = has_failures(&results);
    let format = if args.json {
        CheckFormat::Json
    } else {
        args.format
    };
    match format.shared() {
        Some(shared) => output::print(&results, shared),
        None => output::print_github(&results),
    }

    Ok(if has_failures {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn record_missing_check_timings(results: &check_runner::CheckResults) {
    let Some(observer) = no_mistakes::diagnostics::current() else {
        return;
    };
    let existing = observer
        .snapshot()
        .timings
        .into_iter()
        .map(|entry| entry.label)
        .collect::<std::collections::HashSet<_>>();
    for (label, duration) in &results.timings {
        let Some((label, kind)) = timing_metadata(label, observer.detailed()) else {
            continue;
        };
        if !existing.contains(label) {
            observer.record_duration(label, *duration, kind);
        }
    }
}

fn timing_metadata(
    label: &str,
    detailed: bool,
) -> Option<(&'static str, no_mistakes::diagnostics::TimingKind)> {
    Some(match label {
        "discover" => ("discovery", no_mistakes::diagnostics::TimingKind::Serial),
        "parse_extract" => (
            if detailed { "facts.prepare" } else { "parse" },
            no_mistakes::diagnostics::TimingKind::Serial,
        ),
        "react" => (
            "analysis.react",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        "queues" => (
            "analysis.queues",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        "rules" => (
            "analysis.rules",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        "integration" => (
            "analysis.integration",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        "codebase" => (
            "analysis.codebase",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        "filesystem_rules" => (
            "analysis.filesystem_rules",
            no_mistakes::diagnostics::TimingKind::Parallel,
        ),
        _ => return None,
    })
}

fn has_failures(results: &check_runner::CheckResults) -> bool {
    !results.incomplete.is_empty()
        || !results.react.is_empty()
        || !results.queues.is_empty()
        || !results.rules.is_empty()
        || !results.integration.is_empty()
        || !results.codebase.is_empty()
        || results.warnings.len() > results.analysis_warning_count
        || results
            .baseline_ratchet
            .as_ref()
            .is_some_and(|report| report.has_failures())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod analysis_policy_tests;
