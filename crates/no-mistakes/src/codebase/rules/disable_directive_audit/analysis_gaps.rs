use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::ts_source::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Rule/file pairs whose findings are incomplete in this invocation. A failure
/// without a file, or one naming a configuration property, means the rule's
/// incomplete input cannot be narrowed to the file in the diagnostic.
#[derive(Default)]
pub(super) struct AnalysisGaps {
    files: BTreeSet<String>,
    rules: BTreeSet<String>,
    rule_files: BTreeMap<String, BTreeSet<String>>,
}

impl AnalysisGaps {
    pub(super) fn new(
        root: &Path,
        failures: &[CheckFailure],
        unparsed_files: BTreeSet<String>,
    ) -> Self {
        let mut gaps = Self {
            files: unparsed_files,
            ..Default::default()
        };
        for failure in failures {
            if failure.property.is_none() {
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
