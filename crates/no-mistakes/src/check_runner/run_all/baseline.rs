use super::{BaselineCoverage, PathBuf, PreparedDisableDirectives, Result};

pub(super) fn coverage(
    enabled: bool,
    root: &std::path::Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    plan: &no_mistakes::codebase::check_facts::CheckFactPlan,
    (files, session, directives): (
        &[PathBuf],
        &no_mistakes::codebase::analysis_session::AnalysisSession,
        &PreparedDisableDirectives,
    ),
) -> Result<BaselineCoverage> {
    if enabled {
        BaselineCoverage::planned(root, config, plan)
            .map(|scope| scope.with_observed_advisories(config, files, session, directives))
    } else {
        Ok(BaselineCoverage::Incomplete)
    }
}
