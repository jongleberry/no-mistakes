use super::policy::{diagnostic_bytes, finding};
use super::suppressed_budget::SuppressedBudget;
use super::RULE_ID;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;

pub(super) const MAX_DIAGNOSTIC_BYTES: usize = 1024 * 1024;

pub(super) struct DockerfileBudget<'a> {
    rel: &'a str,
    index: Option<&'a dyn SuppressionIndex>,
    suppressed: SuppressedBudget,
    finding_bytes: usize,
    advisory_bytes: usize,
}

impl<'a> DockerfileBudget<'a> {
    pub(super) fn new(rel: &'a str, index: Option<&'a dyn SuppressionIndex>) -> Self {
        Self {
            rel,
            index,
            suppressed: SuppressedBudget::default(),
            finding_bytes: 0,
            advisory_bytes: 0,
        }
    }

    pub(super) fn append(
        &mut self,
        staged: AnalysisDiagnostics,
        output: &mut AnalysisDiagnostics,
    ) -> bool {
        let mut visible = AnalysisDiagnostics::default();
        for (items, advisory) in [(staged.findings, false), (staged.advisories, true)] {
            for item in items {
                let Some(directive) = self.index.and_then(|index| {
                    index.matching(RULE_ID, item.line.try_into().ok(), true)
                }) else {
                    let rows = if advisory { &mut visible.advisories } else { &mut visible.findings };
                    rows.push(item);
                    continue;
                };
                if !self.suppressed.exhausted_for(directive, MAX_DIAGNOSTIC_BYTES) {
                    let mut suppressed = AnalysisDiagnostics::default();
                    let rows = if advisory { &mut suppressed.advisories } else { &mut suppressed.findings };
                    rows.push(item);
                    self.suppressed.retain(directive, suppressed, MAX_DIAGNOSTIC_BYTES, output);
                }
            }
        }
        self.finding_bytes = self.finding_bytes.saturating_add(diagnostic_bytes(&visible.findings));
        if self.finding_bytes > MAX_DIAGNOSTIC_BYTES {
            output.unanalyzable(Unanalyzable::Report, self.limit(visible.findings[0].line));
            return false;
        }
        output.findings.extend(visible.findings);
        let next = self.advisory_bytes.saturating_add(diagnostic_bytes(&visible.advisories));
        if next <= MAX_DIAGNOSTIC_BYTES {
            output.advisories.extend(visible.advisories);
        } else if self.advisory_bytes <= MAX_DIAGNOSTIC_BYTES {
            output.unanalyzable(Unanalyzable::Advise, self.limit(visible.advisories[0].line));
        }
        self.advisory_bytes = next;
        true
    }

    fn limit(&self, line: usize) -> RuleFinding {
        finding(
            self.rel,
            line,
            "unanalyzable",
            "Dockerfile image diagnostics exceeded their byte budget; simplify repeated image references.".to_owned(),
        )
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
