use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes::codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs;
use no_mistakes::codebase::ts_source::SourceStore;
use std::borrow::Cow;

type SelectedSourceCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

type SessionSourceCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &PreparedFilesystemRuleInputs<'_>,
    Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    bool,
) -> Result<AnalysisDiagnostics>;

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

const SESSION_CHECKS: &[(&str, SessionSourceCheck)] = &[
    (
        rules::NO_GIT_IDENTITY_MUTATION,
        |root, config, files, p, _, defer| {
            rules::no_git_identity_mutation::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
    (
        rules::DOC_CONSISTENCY,
        |root, config, files, p, _, defer| {
            rules::doc_consistency::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
    (
        rules::NO_TEST_GIT_SHA,
        |root, config, files, p, _, defer| {
            rules::no_test_git_sha::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
    (
        rules::INTEGRATION_TEST_NO_MOCKS,
        |root, config, files, p, facts, defer| {
            rules::integration_test_no_mocks::diagnostics_prepared(
                root,
                config,
                files,
                (&p.sources, facts),
                p.snapshot,
                p.session,
                defer,
            )
        },
    ),
    (
        rules::NO_SPARSE_CHECKOUT,
        |root, config, files, p, _, defer| {
            rules::no_sparse_checkout::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
    (
        rules::SWIFT_NO_RAW_PRINT,
        |root, config, files, p, _, defer| {
            rules::swift_no_raw_print::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
    (
        rules::SWIFT_VIEWMODEL_MAIN_ACTOR,
        |root, config, files, p, _, defer| {
            rules::swift_viewmodel_main_actor::diagnostics_prepared(
                root, config, files, &p.sources, p.session, defer,
            )
        },
    ),
];

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let mut remaining = Cow::Borrowed(config);
    let mut diagnostics = AnalysisDiagnostics::default();
    for &(id, check) in CHECKS {
        if rules::rule_enabled(config, id) {
            diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
                check(root, config, files, &prepared.sources, defer_suppression)
            })?);
            super::handled::mark(remaining.to_mut(), |rule| rule == id);
        }
    }
    for &(id, check) in SESSION_CHECKS {
        if rules::rule_enabled(config, id) {
            diagnostics.append(no_mistakes::perf_trace::filesystem_rule(id, || {
                prepared.run_with_advisories(root, config, id, files, facts, |candidates| {
                    check(root, config, candidates, prepared, facts, defer_suppression)
                })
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
                    &prepared.sources,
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
                        .and_then(|value| value.as_str()),
                    Some("rust" | "go" | "csharp" | "swift")
                )
            {
                rule.enabled = false;
            }
        }
    }
    Ok((remaining, diagnostics))
}
