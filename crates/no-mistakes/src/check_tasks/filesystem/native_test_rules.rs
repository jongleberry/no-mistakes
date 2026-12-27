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
    for id in [test_no_skips::RULE_ID, test_no_duplicate_bodies::RULE_ID] {
        if !rules::rule_enabled(config, id) {
            continue;
        }
        let run = |files: &[PathBuf]| {
            if id == test_no_skips::RULE_ID {
                test_no_skips::diagnostics_prepared(
                    root,
                    config,
                    files,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            } else {
                test_no_duplicate_bodies::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            }
        };
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
            prepared.run_with_advisories(root, config, id, files, facts, run)
        })?);
        super::handled::mark(remaining.to_mut(), |rule| rule == id);
    }
    let id = rules::VITEST_CI_PATH_COVERAGE;
    if rules::rule_enabled(config, id) {
        let workflows = prepared
            .workflow_documents
            .map(|inputs| inputs.workflow_documents.as_ref());
        let run = |files: &[PathBuf]| {
            rules::vitest_ci_path_coverage::diagnostics_with_files_from_snapshot_catalog_sources_and_workflows(
                root,
                config,
                files,
                prepared.snapshot,
                prepared.vitest_catalog,
                &prepared.sources,
                workflows,
                defer_suppression,
            )
        };
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
            prepared.run_with_advisories(root, config, id, files, facts, run)
        })?);
        super::handled::mark(remaining.to_mut(), |rule| rule == id);
    }
    for id in [rules::TEST_NO_RETRIES, rules::PLAYWRIGHT_NO_SERIAL] {
        if !rules::rule_enabled(config, id) {
            continue;
        }
        let run = |files: &[PathBuf]| {
            rules::test_reliability::diagnostics_prepared(
                id,
                config,
                rules::test_reliability::Inputs {
                    root,
                    snapshot: prepared.snapshot,
                    files,
                    sources: &prepared.sources,
                    facts,
                    session: prepared.session,
                },
                defer_suppression,
            )
        };
        diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
            prepared.run_with_advisories(root, config, id, files, facts, run)
        })?);
        super::handled::mark(remaining.to_mut(), |rule| rule == id);
    }
    Ok((remaining, diagnostics))
}
