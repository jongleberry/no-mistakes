use crate::check_runner;
use anyhow::{Context, Result};
use clap::Args;
use no_mistakes::cli::resolve_root;
use std::path::PathBuf;
use std::process::ExitCode;
mod format;
mod output;
mod run;
pub(crate) use format::CheckFormat;
use run::{has_failures, run_selected_checks};

#[derive(Args, Debug)]
pub struct CheckArgs {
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
    pub effort: Option<no_mistakes::config::v2::Effort>,
    /// Partial check of named files with one-file rules only. Repeatable.
    #[arg(
        long,
        alias = "file",
        value_name = "PATH",
        conflicts_with = "write_baseline"
    )]
    pub files: Vec<String>,
    /// Run only configured rules matching a selector (rule ID, `group:<name>`, or `requires:schemaCatalogPath`). Repeatable.
    #[arg(long = "only", value_name = "SELECTOR")]
    pub only: Vec<String>,
    /// Skip configured rules matching a selector (rule ID, `group:<name>`, or `requires:schemaCatalogPath`). Repeatable; wins over `--only`.
    #[arg(long = "skip", value_name = "SELECTOR")]
    pub skip: Vec<String>,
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
    pub include_sql_verdicts: bool,
    /// Create the configured check baseline or prune stale entries.
    #[arg(long)]
    pub(crate) write_baseline: bool,
    /// Accept grown counts when rewriting an existing baseline with `--write-baseline`.
    #[arg(long, requires = "write_baseline")]
    pub(crate) allow_growth: bool,
    /// Transfer one uniquely matched complexity allowance using the ID printed by check.
    #[arg(
        long,
        requires = "write_baseline",
        conflicts_with = "allow_growth",
        value_name = "ID"
    )]
    pub(crate) transfer: Option<String>,
    /// Read supplemental PostgreSQL schema from this environment variable.
    #[arg(long, global = true)]
    pub connection_env: Option<String>,
    /// Severity for conflicting catalog definitions.
    #[arg(long, value_enum, global = true)]
    pub catalog_conflicts: Option<check_runner::CatalogConflicts>,
    /// Which definitions to use when catalog facts conflict.
    #[arg(long, value_enum, global = true)]
    pub catalog_conflict_treatment: Option<check_runner::CatalogConflictTreatment>,
    /// Merge-base ref for shrink-only allow lists.
    #[arg(long)]
    pub(crate) base: Option<String>,
    /// Legacy programmatic timing switch. CLI timing flags are root-global.
    #[arg(skip)]
    timings: bool,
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
    output::print_warnings(&results.warnings);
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
        None => output::github::print(&results),
    }
    .context("writing check report to stdout")?;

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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod analysis_policy_tests;
