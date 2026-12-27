use anyhow::Result;
use no_mistakes::codebase::rules::{self, analysis_policy::AnalysisDiagnostics};
use no_mistakes::config::v2::NoMistakesConfig;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

mod topology;

mod checks;
use checks::CHECKS;
pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let mut output = AnalysisDiagnostics::default();
    let mut remaining = topology::run(root, config, prepared, defer_suppression, &mut output)?;
    for &(id, check) in CHECKS {
        if rules::rule_enabled(config, id) {
            // Consume findings and advisories together, without a second file scan.
            let result = no_mistakes::perf_trace::filesystem_rule(id, || {
                if id == rules::github_actions_runner_policy::RULE_ID {
                    let (diag, bare_covered) =
                        rules::github_actions_runner_policy::diagnostics_with_coverage(
                            root,
                            config,
                            files,
                            &prepared.sources,
                            defer_suppression,
                        )?;
                    if let Some(session) = prepared.session {
                        session.record_runner_bare_required_covered(bare_covered);
                    }
                    Ok(diag)
                } else if id == rules::container_image_policy::RULE_ID {
                    rules::container_image_policy::diagnostics_prepared(
                        root,
                        config,
                        files,
                        &prepared.sources,
                        prepared.session,
                        defer_suppression,
                    )
                } else if id == rules::github_actions_cache_key_policy::RULE_ID {
                    rules::github_actions_cache_key_policy::diagnostics_prepared(
                        root,
                        config,
                        files,
                        &prepared.sources,
                        prepared.session,
                        defer_suppression,
                    )
                } else if id == rules::github_actions_env_policy::RULE_ID {
                    rules::github_actions_env_policy::diagnostics_with_files_sources_and_snapshot(
                        root,
                        config,
                        files,
                        &prepared.sources,
                        defer_suppression,
                        prepared.snapshot,
                    )
                } else {
                    check(root, config, files, &prepared.sources, defer_suppression)
                }
            });
            let file_rule_session = prepared.session.filter(|_| {
                matches!(
                    id,
                    rules::github_actions_docker_host_ports::RULE_ID
                        | rules::GITHUB_ACTIONS_NO_POLL_WAIT_JOB
                        | rules::GITHUB_ACTIONS_PR_DIFF_RANGE
                        | rules::github_actions_vitest_project_selection::RULE_ID
                )
            });
            let diagnostics = match file_rule_session {
                Some(session) => session
                    .capture_check_result(id, result)?
                    .unwrap_or_default(),
                None => result?,
            };
            output.append(diagnostics);
            super::handled::mark(remaining.to_mut(), |rule| rule == id);
        }
    }
    Ok((remaining, output))
}

#[cfg(feature = "test-support")]
pub use topology::run as run_topology;
