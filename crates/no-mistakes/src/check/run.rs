use super::{check_runner, CheckArgs, PathBuf, Result};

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
        only: args.only.clone(),
        skip: args.skip.clone(),
    };
    let selects_rules = !options.only.is_empty() || !options.skip.is_empty();
    match (
        args.write_baseline,
        args.effort,
        args.include_sql_verdicts,
        selects_rules,
    ) {
        (true, _, _, _) => {
            check_runner::write_baseline(root, config, tsconfig, suppressed, deadlines, options)
        }
        (false, None, false, false) => {
            check_runner::run_all_with_evidence(root, config, tsconfig, suppressed, deadlines)
        }
        (false, None, true, false) => check_runner::run_all_with_sql_verdicts(
            root, config, tsconfig, suppressed, deadlines, true,
        ),
        (false, _, _, _) => check_runner::run_all_with_options(
            root, config, tsconfig, suppressed, deadlines, options,
        ),
    }
}
