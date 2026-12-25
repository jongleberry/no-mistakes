use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use rules::{test_no_duplicate_bodies, test_no_skips};
use std::borrow::Cow;

/// Runs the native test rules that can answer "cannot tell", for both channels.
pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let mut remaining = Cow::Borrowed(config);
    let mut diagnostics = AnalysisDiagnostics::default();
    if rules::rule_enabled(config, test_no_skips::RULE_ID) {
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(
            test_no_skips::RULE_ID,
            || {
                test_no_skips::diagnostics_prepared(
                    root,
                    config,
                    files,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
        super::handled::mark(remaining.to_mut(), |id| id == test_no_skips::RULE_ID);
    }
    if rules::rule_enabled(config, test_no_duplicate_bodies::RULE_ID) {
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(
            test_no_duplicate_bodies::RULE_ID,
            || {
                test_no_duplicate_bodies::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
        super::handled::mark(remaining.to_mut(), |id| {
            id == test_no_duplicate_bodies::RULE_ID
        });
    }
    Ok((remaining, diagnostics))
}
