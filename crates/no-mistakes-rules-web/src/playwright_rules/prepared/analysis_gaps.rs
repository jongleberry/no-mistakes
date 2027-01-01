use super::{config, BTreeMap, Path, PlaywrightFactPlan, PreparedPlaywrightRules, Prerequisite};
use crate::playwright_rules::{PLAYWRIGHT_PREFER_TEST_ID_LOCATORS, PLAYWRIGHT_TEST_FLOW};
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(in crate::playwright_rules) fn record_check_failures(
    prepared: &PreparedPlaywrightRules,
    session: &no_mistakes_core::codebase::analysis_session::AnalysisSession,
) {
    let Some(state) = super::downcast_state(prepared) else {
        return;
    };
    for failure in prepared.failures() {
        if let Some(files) = state.analysis_gaps.get(failure) {
            session.record_check_failure_analysis_gaps(failure, files.iter().cloned());
        }
        session.record_check_failure(failure.clone());
    }
}

pub(in crate::playwright_rules) fn record_execution_analysis_gaps(
    prepared: &PreparedPlaywrightRules,
    root: &Path,
    session: &no_mistakes_core::codebase::analysis_session::AnalysisSession,
) {
    use super::super::{PLAYWRIGHT_UNIQUE_HTML_IDS, PLAYWRIGHT_UNIQUE_TEST_IDS};

    let Some(state) = super::downcast_state(prepared) else {
        return;
    };
    let fact_plan = prepared.fact_plan_ref();
    let files = state.snapshot.paths_for(root);
    let test_files = fact_plan.test_files_by_project();
    // The combined check aborts before flow evaluation on failure.
    for file in fact_plan.flow_tests() {
        session.record_check_file_analysis_gap(PLAYWRIGHT_TEST_FLOW, file);
    }
    // The combined check discards findings from every ready selection on failure.
    for prepared in &state.selections {
        let Prerequisite::Ready(settings) = &prepared.settings else {
            continue;
        };
        let roots = frontend_roots(root, settings);
        let tests = test_files
            .iter()
            .find(|(project, _)| project == &settings.project);
        for consumer in prepared
            .selection
            .consumers()
            .filter(|&consumer| consumer != PLAYWRIGHT_TEST_FLOW)
        {
            if consumer == PLAYWRIGHT_PREFER_TEST_ID_LOCATORS {
                if let Some((_, files)) = tests {
                    for file in files.iter() {
                        session.record_check_file_analysis_gap(consumer, &file.path);
                    }
                }
            } else if matches!(
                consumer,
                PLAYWRIGHT_UNIQUE_TEST_IDS | PLAYWRIGHT_UNIQUE_HTML_IDS
            ) {
                for file in fact_plan.app_source_files(settings) {
                    session.record_check_file_analysis_gap(consumer, file);
                }
            } else {
                for file in files
                    .iter()
                    .filter(|path| roots.iter().any(|scope| path.starts_with(scope)))
                {
                    session.record_check_file_analysis_gap(consumer, file);
                }
            }
        }
    }
}

pub(super) type AnalysisGaps = BTreeMap<CheckFailure, BTreeSet<PathBuf>>;

pub(super) fn record_config_gaps(
    root: &Path,
    files: &[PathBuf],
    settings: &config::Settings,
    failures: &[CheckFailure],
    flow_filters: Option<&crate::playwright_rules::test_flow::Filters>,
    gaps: &mut AnalysisGaps,
) {
    if failures.is_empty() {
        return;
    }
    let roots = frontend_roots(root, settings);
    for failure in failures {
        let affected = gaps.entry(failure.clone()).or_default();
        affected.extend(failure.file.iter().cloned());
        affected.extend(
            files
                .iter()
                .filter(|path| {
                    // A failed config leaves the test roots unknown. The
                    // flow rule can still narrow by its configured file scope.
                    match failure.consumer.as_str() {
                        PLAYWRIGHT_TEST_FLOW => flow_filters.is_none_or(|filters| {
                            filters.iter().any(|scope| scope.filter.is_match(path))
                        }),
                        PLAYWRIGHT_PREFER_TEST_ID_LOCATORS => true,
                        _ => roots.iter().any(|scope| path.starts_with(scope)),
                    }
                })
                .cloned(),
        );
    }
}

fn frontend_roots(root: &Path, settings: &config::Settings) -> Vec<PathBuf> {
    std::iter::once(&settings.frontend_root)
        .chain(&settings.selector_roots)
        .map(|scope| {
            no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_os_path(root, scope),
            )
        })
        .collect()
}

// A spec checked through any selection has a complete file-local flow result.
// Keep gaps for the remaining candidates and for other consumers.
pub(super) fn exclude_checked_flows(gaps: &mut AnalysisGaps, plan: &PlaywrightFactPlan) {
    for (failure, paths) in gaps {
        if failure.consumer == PLAYWRIGHT_TEST_FLOW {
            paths.retain(|path| !plan.flow_tests().contains(path));
        }
    }
}

#[cfg(test)]
mod tests;
