use super::{
    AnalysisGaps, DirectiveAudit, PreparedDisableDirectives, RuleFinding, SuppressedFinding,
    SuppressionDirective,
};

/// Minimal request-local provenance for every directive that hid a contribution.
/// Public finding deduplication must not discard this suppression usage.
#[doc(hidden)]
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ConsumedDisableDirective {
    pub source_file: String,
    pub rule: String,
    pub directive: SuppressionDirective,
}

impl From<&SuppressedFinding> for ConsumedDisableDirective {
    fn from(finding: &SuppressedFinding) -> Self {
        Self {
            source_file: finding.source_file.clone(),
            rule: finding.rule.clone(),
            directive: finding.directive.clone(),
        }
    }
}
impl PreparedDisableDirectives {
    /// Complete internal consumption, independent of deduplicated public findings.
    pub fn findings_from_consumed(
        &self,
        consumed: &[ConsumedDisableDirective],
    ) -> Vec<RuleFinding> {
        self.audit_consumed(consumed, &AnalysisGaps::default())
            .findings
    }

    pub(super) fn audit_consumed(
        &self,
        consumed: &[ConsumedDisableDirective],
        gaps: &AnalysisGaps,
    ) -> DirectiveAudit {
        let items = consumed
            .iter()
            .map(|i| (i.source_file.as_str(), i.rule.as_str(), &i.directive));
        self.audit_locations(items, gaps)
    }
}
