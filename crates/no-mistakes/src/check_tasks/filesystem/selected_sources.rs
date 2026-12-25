use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::{rules::analysis_policy::AnalysisDiagnostics, ts_source::SourceStore};
use std::borrow::Cow;

type SelectedSourceCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

const CHECKS: &[(&str, SelectedSourceCheck)] = &[
    (
        rules::REQUIRED_DOC_SECTION,
        rules::required_local_docs::diagnostics_with_files_and_sources,
    ),
    (
        rules::TEST_NO_DEPENDENCY_PINS,
        rules::test_no_dependency_pins::diagnostics_with_files_and_sources,
    ),
];

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let mut remaining = Cow::Borrowed(config);
    let mut diagnostics = AnalysisDiagnostics::default();
    for &(id, check) in CHECKS {
        if rules::rule_enabled(config, id) {
            diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
                check(root, config, files, sources, defer_suppression)
            })?);
            super::handled::mark(remaining.to_mut(), |rule| rule == id);
        }
    }
    if rules::rule_enabled(config, rules::TEST_NO_LIVE_REPOSITORY_SCAN)
        && rules::test_no_live_repository_scan::has_native_application(config)
    {
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(
            rules::TEST_NO_LIVE_REPOSITORY_SCAN,
            || {
                rules::test_no_live_repository_scan::check_native(
                    root,
                    config,
                    files,
                    sources,
                    defer_suppression,
                )
            },
        )?);
        // Disable only native applications; TS applications still run in prepared graph phase.
        for rule in &mut remaining.to_mut().rules {
            if rule.rule == rules::TEST_NO_LIVE_REPOSITORY_SCAN
                && matches!(
                    rule.options
                        .get("language")
                        .and_then(serde_yaml::Value::as_str),
                    Some("rust" | "go" | "csharp" | "swift")
                )
            {
                rule.enabled = false;
            }
        }
    }
    Ok((remaining, diagnostics))
}
