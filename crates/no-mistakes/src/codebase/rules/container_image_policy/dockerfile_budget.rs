use super::RULE_ID;
use super::policy::{diagnostic_bytes_with_custom_message, finding};
use super::suppressed_budget::SuppressedBudget;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;

pub(super) const MAX_DIAGNOSTIC_BYTES: usize = 1024 * 1024;
pub(super) const BYTE_BUDGET_MESSAGE: &str =
    "Dockerfile image diagnostics exceeded their byte budget; simplify repeated image references.";

pub(super) struct DockerfileBudget<'a> {
    rel: &'a str,
    index: Option<&'a dyn SuppressionIndex>,
    custom_message: Option<&'a str>,
    suppressed: SuppressedBudget,
    finding_bytes: usize,
    advisory_bytes: usize,
}

impl<'a> DockerfileBudget<'a> {
    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(super) fn new(rel: &'a str, index: Option<&'a dyn SuppressionIndex>) -> Self {
        Self::new_with_custom_message(rel, index, None)
    }

    pub(super) fn new_with_custom_message(
        rel: &'a str,
        index: Option<&'a dyn SuppressionIndex>,
        custom_message: Option<&'a str>,
    ) -> Self {
        Self {
            rel,
            index,
            custom_message,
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
                let Some(directive) = self
                    .index
                    .and_then(|index| index.matching(RULE_ID, item.line.try_into().ok(), true))
                else {
                    let rows = if advisory {
                        &mut visible.advisories
                    } else {
                        &mut visible.findings
                    };
                    rows.push(item);
                    continue;
                };
                if !self
                    .suppressed
                    .exhausted_for(directive, MAX_DIAGNOSTIC_BYTES)
                {
                    let mut suppressed = AnalysisDiagnostics::default();
                    let rows = if advisory {
                        &mut suppressed.advisories
                    } else {
                        &mut suppressed.findings
                    };
                    rows.push(item);
                    self.suppressed.retain_with_custom_message(
                        directive,
                        suppressed,
                        MAX_DIAGNOSTIC_BYTES,
                        self.custom_message,
                        output,
                    );
                }
            }
        }
        self.finding_bytes =
            self.finding_bytes
                .saturating_add(diagnostic_bytes_with_custom_message(
                    &visible.findings,
                    self.custom_message,
                ));
        if self.finding_bytes > MAX_DIAGNOSTIC_BYTES {
            output.unanalyzable(Unanalyzable::Report, self.limit(visible.findings[0].line));
            return false;
        }
        output.findings.extend(visible.findings);
        let next = self
            .advisory_bytes
            .saturating_add(diagnostic_bytes_with_custom_message(
                &visible.advisories,
                self.custom_message,
            ));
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
            BYTE_BUDGET_MESSAGE.to_owned(),
        )
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
