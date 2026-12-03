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
mod tests {
    use super::*;
    use crate::codebase::ts_source::DisableCommentIndex;
    use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

    #[test]
    fn suppressed_images_and_excess_advisories_leave_room_for_visible_failures() {
        let index = DisableCommentIndex::new("# no-mistakes-disable-next-line container-image-policy: fixture\nFROM ignored");
        let rel = "Dockerfile";
        let mut budget = DockerfileBudget::new(rel, Some(&index));
        let mut output = AnalysisDiagnostics::default();
        let oversized = "x".repeat(MAX_DIAGNOSTIC_BYTES);
        let mut suppressed = AnalysisDiagnostics::default();
        suppressed.findings.push(finding(rel, 2, "ignored", oversized.clone()));
        assert!(budget.append(suppressed, &mut output));

        let mut advisory = AnalysisDiagnostics::default();
        advisory.advisories.push(finding(rel, 3, "unknown", oversized.clone()));
        advisory.advisories.push(finding(rel, 4, "unknown", oversized.clone()));
        assert!(budget.append(advisory, &mut output));
        assert_eq!(output.advisories.len(), 1);

        let mut visible = AnalysisDiagnostics::default();
        visible.findings.push(finding(rel, 5, "redis:7", "disallowed".to_owned()));
        assert!(budget.append(visible, &mut output));
        retain_unsuppressed_with_index(&mut output.findings, &index);
        assert_eq!(output.findings.len(), 1);
        assert_eq!(output.findings[0].target.as_deref(), Some("redis:7"));

        let mut failure = AnalysisDiagnostics::default();
        failure.findings.push(finding(rel, 6, "large", oversized));
        assert!(!budget.append(failure, &mut output));
        assert!(output.findings[1].message.contains("exceeded their byte budget"));
    }

    #[test]
    fn budget_preserves_distinct_suppressed_advisories_and_reports_visible_overflow_once() {
        let source = concat!(
            "# no-mistakes-disable-next-line container-image-policy: first fixture\n",
            "FROM ignored\n",
            "FROM ignored # no-mistakes-disable-line container-image-policy: second fixture\n",
        );
        let index = DisableCommentIndex::new(source);
        let rel = "Dockerfile";
        let mut budget = DockerfileBudget::new(rel, Some(&index));
        let mut output = AnalysisDiagnostics::default();
        let oversized = "x".repeat(MAX_DIAGNOSTIC_BYTES);
        for (line, detail) in [
            (2, oversized.clone()),
            (2, "another finding on the first line".to_owned()),
            (3, "finding on the second line".to_owned()),
            (4, oversized),
            (5, "excess advisory".to_owned()),
        ] {
            let mut staged = AnalysisDiagnostics::default();
            staged.advisories.push(finding(rel, line, "unknown", detail));
            assert!(budget.append(staged, &mut output));
        }
        assert_eq!(output.advisories.iter().map(|item| item.line).collect::<Vec<_>>(), [2, 3, 4]);
        assert!(diagnostic_bytes(&output.advisories) < 1024);
        assert!(output.advisories[0].message.contains("matched this directive"));
        assert!(output.advisories[2].message.contains("exceeded their byte budget"));
    }
}
