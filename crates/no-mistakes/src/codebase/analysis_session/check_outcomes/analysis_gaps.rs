use super::super::AnalysisSession;
use crate::codebase::check_outcome::CheckFailure;
use std::path::{Path, PathBuf};

impl AnalysisSession {
    pub fn record_check_file_analysis_gap(&self, consumer: &str, file: &Path) {
        self.check_outcomes
            .file_analysis_gaps
            .insert((consumer.to_owned(), file.to_owned()), ());
    }

    pub fn record_check_failure_analysis_gaps(
        &self,
        failure: &CheckFailure,
        files: impl IntoIterator<Item = PathBuf>,
    ) {
        for file in files {
            self.record_check_file_analysis_gap(&failure.consumer, &file);
        }
        self.check_outcomes
            .failures_with_file_analysis_gaps
            .insert(failure.clone(), ());
    }

    pub fn check_failure_has_analysis_gaps(&self, failure: &CheckFailure) -> bool {
        self.check_outcomes
            .failures_with_file_analysis_gaps
            .contains_key(failure)
    }

    pub fn check_file_analysis_gaps(&self) -> Vec<(String, PathBuf)> {
        let mut gaps: Vec<_> = self
            .check_outcomes
            .file_analysis_gaps
            .iter()
            .map(|entry| entry.key().clone())
            .collect();
        gaps.sort();
        gaps
    }
}
