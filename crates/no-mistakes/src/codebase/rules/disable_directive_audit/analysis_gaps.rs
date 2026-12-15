use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Rule/file pairs whose findings are incomplete in this invocation. Unless a
/// producer records exact file gaps, a failure without a file or one naming a
/// configuration property cannot be narrowed to the file in the diagnostic.
#[derive(Default)]
pub(super) struct AnalysisGaps {
    files: BTreeSet<String>,
    rules: BTreeSet<String>,
    rule_files: BTreeMap<String, BTreeSet<String>>,
}

impl AnalysisGaps {
    pub(super) fn new(
        root: &Path,
        session: &AnalysisSession,
        unparsed_files: BTreeSet<String>,
    ) -> Self {
        let mut gaps = Self {
            files: unparsed_files,
            ..Default::default()
        };
        for failure in session.check_failures() {
            if session.check_failure_has_analysis_gaps(&failure) {
                continue;
            }
            // A failed finite-set input aborts all comparisons, including
            // findings on the readable sides of those comparisons.
            if failure.property.is_none()
                && failure.consumer != crate::codebase::rules::finite_set_consistency::RULE_ID
            {
                if let Some(file) = &failure.file {
                    gaps.rule_files
                        .entry(failure.consumer.clone())
                        .or_default()
                        .insert(relative_slash_path(root, file));
                    continue;
                }
            }
            gaps.rules.insert(failure.consumer.clone());
        }
        for (rule, file) in session.check_file_analysis_gaps() {
            gaps.rule_files
                .entry(rule)
                .or_default()
                .insert(relative_slash_path(root, &file));
        }
        gaps
    }

    pub(super) fn contains(&self, rule: &str, file: &str) -> bool {
        self.files.contains(file)
            || self.rules.contains(rule)
            || self
                .rule_files
                .get(rule)
                .is_some_and(|files| files.contains(file))
    }
}
