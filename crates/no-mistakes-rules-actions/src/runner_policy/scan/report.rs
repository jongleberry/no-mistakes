use super::WorkflowScan;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn finding(rel: &str, line: usize, target: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: crate::runner_policy::RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(target.into()),
    }
}

impl WorkflowScan {
    pub fn report_restricted_action_budget(&mut self, rel: &str, policy: Unanalyzable) {
        if self.restricted_action_budget.dropped_known_action()
            && self.restricted_action_budget.mark_dropped_action_reported()
        {
            let detail =
                "a known disallowed action was omitted after the per-workflow diagnostic limit.";
            self.diagnostics
                .findings
                .push(finding(rel, 0, "unanalyzable", detail.into()));
        }
        if self.restricted_action_budget.exhausted()
            && self.restricted_action_budget.mark_exhaustion_reported()
        {
            let detail = "restricted action checks reached their per-workflow work limit; remaining actions were not checked.";
            self.diagnostics
                .unanalyzable(policy, finding(rel, 0, "unanalyzable", detail.into()));
        }
    }

    pub fn report_workflow(&mut self, rel: &str, line: usize, detail: &str, policy: Unanalyzable) {
        self.unresolved_workflow = true;
        self.diagnostics
            .unanalyzable(policy, finding(rel, line, "unanalyzable", detail.into()));
    }
}
