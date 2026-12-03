use super::finding;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};

const MAX_WORKFLOW_DIAGNOSTIC_BYTES: usize = 1024 * 1024;

pub(super) struct DiagnosticBudget {
    remaining: Option<usize>,
    retained_findings: usize,
    retained_advisories: usize,
    dropped_findings: bool,
}

impl Default for DiagnosticBudget {
    fn default() -> Self {
        Self { remaining: Some(MAX_WORKFLOW_DIAGNOSTIC_BYTES), retained_findings: 0, retained_advisories: 0, dropped_findings: false }
    }
}

impl DiagnosticBudget {
    pub(super) fn retain_new(&mut self, diagnostics: &mut AnalysisDiagnostics) {
        let before = diagnostics.findings.len();
        self.retain(&mut diagnostics.findings, self.retained_findings);
        self.dropped_findings |= diagnostics.findings.len() < before;
        self.retained_findings = diagnostics.findings.len();
        self.retain(&mut diagnostics.advisories, self.retained_advisories);
        self.retained_advisories = diagnostics.advisories.len();
    }

    fn retain(&mut self, findings: &mut Vec<RuleFinding>, first: usize) {
        let retained = findings[first..].iter().take_while(|finding| {
            let bytes = std::mem::size_of::<RuleFinding>()
                + finding.file.len()
                + finding.rule.len()
                + finding.message.len()
                + finding.target.as_ref().map_or(0, String::len);
            self.remaining = self.remaining.and_then(|left| left.checked_sub(bytes));
            self.remaining.is_some()
        }).count();
        findings.truncate(first + retained);
    }

    pub(super) fn report_overflow(
        &self,
        rel: &str,
        policy: Unanalyzable,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        if self.remaining.is_some() {
            return;
        }
        let finding = finding(rel, 0, "unanalyzable", "runner policy reached the workflow diagnostic size limit.".into());
        if self.dropped_findings {
            diagnostics.findings.push(finding);
        } else {
            diagnostics.unanalyzable(policy, finding);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
