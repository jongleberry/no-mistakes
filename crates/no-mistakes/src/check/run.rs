use super::{check_runner, CheckArgs, PathBuf, Result};

#[cfg(any(test, feature = "test-support"))]
pub fn run_root_for_test(root: PathBuf) -> Result<std::process::ExitCode> {
    super::run(CheckArgs {
        root,
        config: None,
        tsconfig: None,
        effort: None,
        files: Vec::new(),
        only: Vec::new(),
        skip: Vec::new(),
        format: super::CheckFormat::Human,
        json: false,
        include_suppressed: false,
        include_runner_config_deadlines: false,
        write_baseline: false,
        allow_growth: false,
        include_sql_verdicts: false,
        connection_env: None,
        catalog_conflicts: Default::default(),
        catalog_conflict_treatment: Default::default(),
        base: None,
        timings: false,
        verbose_timings: false,
    })
}

pub(super) fn run_selected_checks(
    root: PathBuf,
    args: &CheckArgs,
) -> Result<check_runner::CheckResults> {
    let config = args.config.clone();
    let tsconfig = args.tsconfig.clone();
    let suppressed = args.include_suppressed;
    let deadlines = args.include_runner_config_deadlines;
    let options = check_runner::AnalysisOptions {
        effort: args.effort,
        include_sql_verdicts: args.include_sql_verdicts,
        files: (!args.files.is_empty()).then(|| args.files.clone()),
        only: args.only.clone(),
        skip: args.skip.clone(),
        connection_env: args.connection_env.clone(),
        catalog_conflicts: args.catalog_conflicts,
        catalog_conflict_treatment: args.catalog_conflict_treatment,
        base: args.base.clone(),
    };
    let has_overrides = options.files.is_some()
        || !options.only.is_empty()
        || !options.skip.is_empty()
        || options.connection_env.is_some()
        || options.catalog_conflicts.is_some()
        || options.catalog_conflict_treatment.is_some()
        || options.base.is_some();
    match (
        args.write_baseline,
        args.allow_growth,
        args.effort,
        args.include_sql_verdicts,
        has_overrides,
    ) {
        (true, true, _, _, _) => check_runner::write_baseline_allow_growth(
            root, config, tsconfig, suppressed, deadlines, options,
        ),
        (true, false, _, _, _) => {
            check_runner::write_baseline(root, config, tsconfig, suppressed, deadlines, options)
        }
        (false, _, None, false, false) => {
            check_runner::run_all_with_evidence(root, config, tsconfig, suppressed, deadlines)
        }
        (false, _, None, true, false) => check_runner::run_all_with_sql_verdicts(
            root, config, tsconfig, suppressed, deadlines, true,
        ),
        (false, _, _, _, _) => check_runner::run_all_with_options(
            root, config, tsconfig, suppressed, deadlines, options,
        ),
    }
}
