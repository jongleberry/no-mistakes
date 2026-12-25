use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use std::borrow::Cow;

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let id = rules::CONFIG_PATH_REFERENCES;
    if !rules::rule_enabled(config, id) {
        return Ok((Cow::Borrowed(config), AnalysisDiagnostics::default()));
    }
    let result = no_mistakes::perf_trace::filesystem_rule(id, || {
        // References may point below a folder that source discovery skips.
        let files = rules::filesystem_dispatch::rule_candidates(
            root,
            config,
            files,
            prepared.snapshot,
            id,
        )?;
        rules::config_path_references::diagnostics_with_files_and_sources(
            root,
            config,
            &files,
            &prepared.sources,
            defer_suppression,
        )
    });
    // A failure here must not drop the results of the other rules.
    let diagnostics = match prepared.session {
        Some(session) => session
            .capture_check_result(id, result)?
            .unwrap_or_default(),
        None => result?,
    };
    let mut remaining = config.clone();
    super::handled::mark(&mut remaining, |rule| rule == id);
    Ok((Cow::Owned(remaining), diagnostics))
}
