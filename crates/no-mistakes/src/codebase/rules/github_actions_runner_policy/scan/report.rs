use super::WorkflowScan;
use crate::codebase::rules::suppress_domain_findings_with_sources;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{
    finding::RuleFinding,
    suppression::{SuppressedFinding, SuppressionTarget},
};
use std::path::Path;

pub(in crate::codebase::rules::github_actions_runner_policy) fn finding(
    rel: &str,
    line: usize,
    target: &str,
    detail: String,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(target.into()),
    }
}

pub(in crate::codebase::rules::github_actions_runner_policy) fn classify_suppression(
    root: &Path,
    sources: &SourceStore,
    finding: &RuleFinding,
    advisory: bool,
) -> Option<SuppressedFinding> {
    let mut candidate = vec![finding];
    let mut suppressed = suppress_domain_findings_with_sources(root, &mut candidate, sources, |item| {
        SuppressionTarget {
            domain: "filesystem",
            rule: &item.rule,
            file: &item.file,
            line: Some(item.line),
            reason: &item.message,
            identity: None,
        }
    });
    suppressed.pop().map(|mut record| {
        record.native_advisory = advisory;
        record
    })
}

impl WorkflowScan {
    pub(super) fn report_restricted_action_budget(&mut self, rel: &str, policy: Unanalyzable) {
        let dropped = self.restricted_action_budget.dropped_known_action();
        if (!dropped && !self.restricted_action_budget.exhausted())
            || !self.restricted_action_budget.mark_incomplete_reported()
        {
            return;
        }
        let detail = if dropped {
            "a known disallowed action was omitted after the per-workflow diagnostic limit."
        } else {
            "restricted action checks reached their per-workflow work limit; remaining actions were not checked."
        };
        let finding = finding(rel, 0, "unanalyzable", detail.into());
        if dropped {
            self.diagnostics.findings.push(finding);
        } else {
            self.diagnostics.unanalyzable(policy, finding);
        }
    }

    pub(super) fn report_workflow(&mut self, rel: &str, line: usize, detail: &str, policy: Unanalyzable) {
        self.unresolved_workflow = true;
        self.diagnostics.unanalyzable(policy, finding(rel, line, "unanalyzable", detail.into()));
    }
}
