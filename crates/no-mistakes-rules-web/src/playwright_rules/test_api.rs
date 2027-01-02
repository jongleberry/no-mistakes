use super::{check_with_facts_outcome, check_with_prepared_facts_outcome, PreparedPlaywrightRules};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

pub(crate) fn check_with_facts(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    Ok(check_with_facts_outcome(root, config_path, config, facts, &session)?.findings)
}

pub(crate) fn check_with_prepared_facts(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    prepared: &PreparedPlaywrightRules,
) -> Result<Vec<RuleFinding>> {
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    Ok(
        check_with_prepared_facts_outcome(root, config_path, config, facts, (prepared, &session))?
            .findings,
    )
}
