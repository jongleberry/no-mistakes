use super::AnalysisSession;
use no_mistakes_testing_engine::test_no_duplicate_bodies::ReportedTest;
use std::sync::Arc;

pub(super) type ExactGroups = Arc<Vec<Vec<ReportedTest>>>;

impl AnalysisSession {
    pub fn set_duplicate_body_exact_groups(&self, groups: Vec<Vec<ReportedTest>>) {
        let _ = self
            .check_outcomes
            .duplicate_body_exact_groups
            .set(Arc::new(groups));
    }

    pub fn duplicate_body_exact_groups(&self) -> Option<&[Vec<ReportedTest>]> {
        self.check_outcomes
            .duplicate_body_exact_groups
            .get()
            .map(|groups| groups.as_slice())
    }
}
