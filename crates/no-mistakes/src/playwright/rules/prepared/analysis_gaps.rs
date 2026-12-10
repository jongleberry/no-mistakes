use super::*;
use crate::codebase::check_outcome::CheckFailure;
use std::collections::BTreeSet;
use std::path::PathBuf;

impl PreparedPlaywrightRules {
    pub fn record_check_failures(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) {
        for failure in &self.failures {
            if let Some(files) = self.analysis_gaps.get(failure) {
                session.record_check_failure_analysis_gaps(failure, files.iter().cloned());
            }
            session.record_check_failure(failure.clone());
        }
    }
}

pub(super) type AnalysisGaps = BTreeMap<CheckFailure, BTreeSet<PathBuf>>;

pub(super) fn record_config_gaps(
    root: &Path,
    files: &[PathBuf],
    settings: &config::Settings,
    failures: &[CheckFailure],
    gaps: &mut AnalysisGaps,
) {
    if failures.is_empty() {
        return;
    }
    let roots: Vec<_> = std::iter::once(&settings.frontend_root)
        .chain(&settings.selector_roots)
        .map(|scope| {
            crate::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_os_path(root, scope),
            )
        })
        .collect();
    for failure in failures {
        let affected = gaps.entry(failure.clone()).or_default();
        affected.extend(failure.file.iter().cloned());
        affected.extend(
            files
                .iter()
                .filter(|path| {
                    // A failed config leaves the test roots unknown. Locator
                    // findings can be in test files outside the frontend roots.
                    failure.consumer == super::super::PLAYWRIGHT_PREFER_TEST_ID_LOCATORS
                        || roots.iter().any(|scope| path.starts_with(scope))
                })
                .cloned(),
        );
    }
}
