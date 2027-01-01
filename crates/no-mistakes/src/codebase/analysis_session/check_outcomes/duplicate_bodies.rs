use super::AnalysisSession;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_testing_engine::test_no_duplicate_bodies::ReportedTest;

pub(super) struct ExactGroups {
    groups: Vec<Vec<ReportedTest>>,
    advisory: bool,
}

impl AnalysisSession {
    // Each dispatcher can disable already handled rules in its local config.
    // Capture each severity while its own rule is running.
    pub fn set_duplicate_body_exact_groups(&self, groups: Vec<Vec<ReportedTest>>, advisory: bool) {
        let _ = self
            .check_outcomes
            .duplicate_body_exact_groups
            .set(ExactGroups { groups, advisory });
    }

    pub fn duplicate_body_exact_groups(
        &self,
        config: &NoMistakesConfig,
    ) -> Option<&[Vec<ReportedTest>]> {
        let report = self.check_outcomes.duplicate_body_exact_groups.get()?;
        // The ratchet applies advisory allowances after the rules run.
        if report.advisory
            && (config.baseline_ratchet.is_some()
                || !config.rule_is_advisory(crate::codebase::rules::DUPLICATION))
        {
            return None;
        }
        Some(&report.groups)
    }
}
