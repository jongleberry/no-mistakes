use no_mistakes::config::v2::Effort;

pub use no_mistakes::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts};

#[derive(Default)]
pub struct AnalysisOptions {
    pub effort: Option<Effort>,
    pub include_sql_verdicts: bool,
    pub only: Vec<String>,
    pub skip: Vec<String>,
    pub connection_env: Option<String>,
    pub catalog_conflicts: Option<CatalogConflicts>,
    pub catalog_conflict_treatment: Option<CatalogConflictTreatment>,
}
use crate::check_runner::CheckResults;
use anyhow::Result;
use std::path::PathBuf;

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
            (no_mistakes::invocation::check_timeout, true),
        )
    })
}

pub(in crate::check_runner) fn run_all_with_session_options(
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
        (no_mistakes::invocation::check_timeout, false),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "discovery_deadline_tests.rs"]
mod discovery_deadline_tests;
