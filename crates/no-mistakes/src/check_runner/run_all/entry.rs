use no_mistakes::config::v2::Effort;

use no_mistakes::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts};

#[derive(Default)]
pub struct AnalysisOptions {
    pub transfer: Option<String>,
    pub effort: Option<Effort>,
    pub include_sql_verdicts: bool,
    pub files: Option<Vec<String>>,
    pub only: Vec<String>,
    pub skip: Vec<String>,
    pub connection_env: Option<String>,
    pub catalog_conflicts: Option<CatalogConflicts>,
    pub catalog_conflict_treatment: Option<CatalogConflictTreatment>,
    /// Merge-base ref for shrink-only allow lists (`check --base`).
    pub base: Option<String>,
}
use crate::check_runner::CheckResults;
use anyhow::Result;
use no_mistakes::codebase::rules::rule_selectors::RuleSelection;
use std::path::{Path, PathBuf};

mod selection;

pub fn run_all_with_evidence(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
) -> Result<CheckResults> {
    run_all_with_sql_verdicts(
        root,
        config_path,
        tsconfig_path,
        include_suppressed,
        include_runner_config_deadlines,
        false,
    )
}

pub fn run_all_with_sql_verdicts(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    include_sql_verdicts: bool,
) -> Result<CheckResults> {
    run_all_with_options(
        root,
        config_path,
        tsconfig_path,
        include_suppressed,
        include_runner_config_deadlines,
        AnalysisOptions {
            effort: None,
            include_sql_verdicts,
            ..Default::default()
        },
    )
}

pub fn run_all_with_options(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
) -> Result<CheckResults> {
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
        no_mistakes::diagnostics::current(),
    );
    no_mistakes::ast::with_request_parse_cache(|| {
        super::run_all_with_session_options(
            &session,
            root,
            config_path,
            tsconfig_path,
            include_suppressed,
            include_runner_config_deadlines,
            options,
        )
    })
}

pub fn write_baseline(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
) -> Result<CheckResults> {
    write_baseline_mode(
        root,
        config_path,
        tsconfig_path,
        include_suppressed,
        include_runner_config_deadlines,
        options,
        no_mistakes::check_ratchet::BaselineWriteMode::Write,
    )
}

pub fn write_baseline_allow_growth(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
) -> Result<CheckResults> {
    write_baseline_mode(
        root,
        config_path,
        tsconfig_path,
        include_suppressed,
        include_runner_config_deadlines,
        options,
        no_mistakes::check_ratchet::BaselineWriteMode::WriteAllowGrowth,
    )
}

fn write_baseline_mode(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
    mode: no_mistakes::check_ratchet::BaselineWriteMode,
) -> Result<CheckResults> {
    anyhow::ensure!(
        options.files.is_none(),
        "writing a baseline requires a full check"
    );
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
        no_mistakes::diagnostics::current(),
    );
    no_mistakes::ast::with_request_parse_cache(|| {
        super::run(
            &session,
            root,
            (config_path, tsconfig_path),
            include_suppressed,
            include_runner_config_deadlines,
            options,
            (no_mistakes::invocation::check_timeout, mode),
        )
    })
}

pub(crate) fn run_all_with_session_options(
    session: &std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    include_suppressed: bool,
    include_runner_config_deadlines: bool,
    options: AnalysisOptions,
) -> Result<CheckResults> {
    super::run(
        session,
        root,
        (config_path, tsconfig_path),
        include_suppressed,
        include_runner_config_deadlines,
        options,
        (
            no_mistakes::invocation::check_timeout,
            no_mistakes::check_ratchet::BaselineWriteMode::ReadOnly,
        ),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod annotation_demand_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod annotation_excluded_roots_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod annotation_scope_work_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod annotation_shared_init_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "discovery_deadline_tests.rs"]
mod discovery_deadline_tests;
