use super::super::super::suppression_accounting::SuppressionAccounting;
use no_mistakes_rule_kernel::suppression::SuppressedFinding;

const MAX_ACTION_WORK: usize = 1024 * 1024;
const MAX_ACTION_FINDINGS: usize = 128;
const MAX_SUPPRESSED_ACTION_RECORDS: usize = 128;

pub(in crate::codebase::rules::github_actions_runner_policy) struct RestrictedActionBudget {
    remaining_work: usize,
    findings: usize,
    max_findings: usize,
    exhausted: bool,
    exhaustion_reported: bool,
    dropped_action_reported: bool,
    dropped_known_action: bool,
    suppressed_records: usize,
    suppression: SuppressionAccounting,
}

impl Default for RestrictedActionBudget {
    fn default() -> Self {
        Self::with_limits(MAX_ACTION_WORK, MAX_ACTION_FINDINGS)
    }
}

impl RestrictedActionBudget {
    pub(in crate::codebase::rules::github_actions_runner_policy) fn with_limits(
        work: usize,
        findings: usize,
    ) -> Self {
        Self {
            remaining_work: work,
            findings: 0,
            max_findings: findings,
            exhausted: false,
            exhaustion_reported: false,
            dropped_action_reported: false,
            dropped_known_action: false,
            suppressed_records: 0,
            suppression: SuppressionAccounting::default(),
        }
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn exhausted(&self) -> bool {
        self.exhausted
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn mark_exhaustion_reported(
        &mut self,
    ) -> bool {
        if self.exhaustion_reported {
            return false;
        }
        self.exhaustion_reported = true;
        true
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn mark_dropped_action_reported(
        &mut self,
    ) -> bool {
        if self.dropped_action_reported {
            return false;
        }
        self.dropped_action_reported = true;
        true
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn dropped_known_action(
        &self,
    ) -> bool {
        self.dropped_known_action
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn drop_known_action(&mut self) {
        self.dropped_known_action = true;
    }

    pub(super) fn record_suppressed(&mut self, record: &mut SuppressedFinding) -> bool {
        let detailed = self.suppressed_records < MAX_SUPPRESSED_ACTION_RECORDS;
        if detailed {
            self.suppressed_records += 1;
        }
        self.suppression.retain(record, detailed)
    }

    pub(super) fn record_finding(&mut self) -> bool {
        if self.findings >= self.max_findings {
            return false;
        }
        self.findings += 1;
        true
    }

    pub(super) fn examine(&mut self, work: usize) -> bool {
        let Some(remaining) = self.remaining_work.checked_sub(work) else {
            self.exhausted = true;
            return false;
        };
        self.remaining_work = remaining;
        true
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn exhaust(&mut self) {
        self.exhausted = true;
    }
}
