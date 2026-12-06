use super::super::suppression_accounting::SuppressionAccounting;
use super::{classify_suppression, finding};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use std::path::Path;

const MAX_WORKFLOW_DIAGNOSTIC_BYTES: usize = 1024 * 1024;

pub(super) struct DiagnosticBudget<'a> {
    root: Option<&'a Path>,
    sources: Option<&'a SourceStore>,
    message_override: Option<&'a str>,
    remaining: Option<usize>,
    remaining_suppressed: usize,
    retained_findings: usize,
    retained_advisories: usize,
    retained_suppressed: usize,
    dropped_findings: bool,
    dropped_diagnostics: bool,
    suppression: SuppressionAccounting,
}

impl Default for DiagnosticBudget<'_> {
    fn default() -> Self {
        Self {
            root: None,
            sources: None,
            message_override: None,
            remaining: Some(MAX_WORKFLOW_DIAGNOSTIC_BYTES),
            remaining_suppressed: MAX_WORKFLOW_DIAGNOSTIC_BYTES,
            retained_findings: 0,
            retained_advisories: 0,
            retained_suppressed: 0,
            dropped_findings: false,
            dropped_diagnostics: false,
            suppression: SuppressionAccounting::default(),
        }
    }
}

impl<'a> DiagnosticBudget<'a> {
    pub(super) fn new(
        root: &'a Path,
        sources: &'a SourceStore,
        message_override: Option<&'a str>,
    ) -> Self {
        Self {
            root: Some(root),
            sources: Some(sources),
            message_override,
            ..Self::default()
        }
    }

    pub(super) fn retain_new(&mut self, diagnostics: &mut AnalysisDiagnostics) {
        let first_finding = self.retained_findings;
        self.retain(
            &mut diagnostics.findings,
            &mut diagnostics.suppressed,
            first_finding,
            true,
        );
        self.retained_findings = diagnostics.findings.len();
        let first_advisory = self.retained_advisories;
        self.retain(
            &mut diagnostics.advisories,
            &mut diagnostics.suppressed,
            first_advisory,
            false,
        );
        self.retained_advisories = diagnostics.advisories.len();
        self.retain_suppressed(&mut diagnostics.suppressed);
    }

    fn retain(
        &mut self,
        findings: &mut Vec<RuleFinding>,
        suppressed: &mut Vec<no_mistakes_rule_kernel::suppression::SuppressedFinding>,
        first: usize,
        blocking: bool,
    ) {
        let mut kept = first;
        let mut index = first;
        while index < findings.len() {
            if let Some(record) = self
                .root
                .zip(self.sources)
                .and_then(|(root, sources)| {
                    classify_suppression(root, sources, &findings[index], !blocking)
                })
            {
                suppressed.push(record);
            } else {
                let bytes = self.finding_bytes(&findings[index]);
                if let Some(remaining) = self.remaining.and_then(|left| left.checked_sub(bytes)) {
                    self.remaining = Some(remaining);
                    if kept != index {
                        findings.swap(kept, index);
                    }
                    kept += 1;
                } else {
                    self.remaining = None;
                    self.dropped_diagnostics = true;
                    self.dropped_findings |= blocking;
                }
            }
            index += 1;
        }
        findings.truncate(kept);
    }

    fn retain_suppressed(
        &mut self,
        suppressed: &mut Vec<no_mistakes_rule_kernel::suppression::SuppressedFinding>,
    ) {
        let mut kept = self.retained_suppressed;
        let mut index = kept;
        while index < suppressed.len() {
            let record = &suppressed[index];
            let bytes =
                std::mem::size_of::<no_mistakes_rule_kernel::suppression::SuppressedFinding>()
                    + record.domain.len()
                    + record.rule.len()
                    + record.file.len()
                    + record.source_file.len()
                    + self.message_bytes(record.line.unwrap_or(0), &record.reason)
                    + 64;
            let remaining = self.remaining_suppressed.checked_sub(bytes);
            if self
                .suppression
                .retain(&mut suppressed[index], remaining.is_some())
            {
                if let Some(left) = remaining {
                    self.remaining_suppressed = left;
                }
                if kept != index {
                    suppressed.swap(kept, index);
                }
                kept += 1;
            }
            index += 1;
        }
        suppressed.truncate(kept);
        self.retained_suppressed = kept;
    }

    fn finding_bytes(&self, finding: &RuleFinding) -> usize {
        std::mem::size_of::<RuleFinding>()
            + finding.file.len()
            + finding.rule.len()
            + self.message_bytes(finding.line, &finding.message)
            + finding.target.as_ref().map_or(0, String::len)
    }

    fn message_bytes(&self, line: usize, message: &str) -> usize {
        if line == 0 {
            message.len()
        } else {
            message.len().max(self.message_override.map_or(0, str::len))
        }
    }

    pub(super) fn report_overflow(
        &self,
        rel: &str,
        policy: Unanalyzable,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        if !self.dropped_diagnostics {
            return;
        }
        let finding = finding(
            rel,
            0,
            "unanalyzable",
            "runner policy reached the workflow diagnostic size limit.".into(),
        );
        if self.dropped_findings {
            diagnostics.findings.push(finding);
        } else {
            diagnostics.unanalyzable(policy, finding);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
