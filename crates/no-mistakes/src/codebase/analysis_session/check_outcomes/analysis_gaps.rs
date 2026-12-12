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

impl AnalysisSession {
    #[doc(hidden)]
    pub fn record_rule_application_analysis_gaps(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
        files: &[PathBuf],
    ) -> anyhow::Result<()> {
        for file in crate::codebase::rules::selected_rule_files(root, config, rule, files)? {
            self.record_check_file_analysis_gap(&rule.rule, &file);
        }
        Ok(())
    }

    pub(crate) fn capture_application_error(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        consumer: &str,
        files: &[PathBuf],
        error: anyhow::Error,
    ) -> anyhow::Result<()> {
        let failure = self.partial_check_failure(consumer, error)?;
        self.record_application_failure_analysis_gaps(
            root,
            config,
            std::slice::from_ref(&failure),
            files,
        )?;
        self.record_check_failure(failure);
        Ok(())
    }

    /// A rule application that aborts before producing anything analyzed none
    /// of its files, so every file it would have analyzed is a gap, not only
    /// the file named in the diagnostic.
    pub(crate) fn record_application_failure_analysis_gaps(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        failures: &[CheckFailure],
        files: &[PathBuf],
    ) -> anyhow::Result<()> {
        let Some(first) = failures.first() else {
            return Ok(());
        };
        for rule in config.rule_applications(&first.consumer) {
            self.record_rule_application_analysis_gaps(root, config, rule, files)?;
        }
        for failure in failures {
            self.record_check_failure_analysis_gaps(failure, []);
        }
        Ok(())
    }
}
