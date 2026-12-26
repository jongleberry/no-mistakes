use super::super::{retry_count, Collector};
use super::choices::{Choice, Choices};
use super::condition::BranchOutcome;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

const MAX_CONDITIONAL_BRANCHES: usize = 64;

pub(super) enum SerialMatch {
    Clean,
    Serial,
    Unanalyzable,
}

pub(super) enum RetryEval {
    Known(u64),
    Unverified,
    Unanalyzable,
}

#[derive(Default)]
struct RetryBounds {
    proven: Option<Option<u64>>,
    uncertain: Option<Option<u64>>,
    exhausted: bool,
}

impl RetryBounds {
    fn record(&mut self, value: Option<u64>, uncertain: bool) {
        let slot = if uncertain {
            &mut self.uncertain
        } else {
            &mut self.proven
        };
        *slot = Some(match (*slot, value) {
            (None, next) => next,
            (Some(None), _) | (_, None) => None,
            (Some(Some(a)), Some(b)) => Some(a.max(b)),
        });
    }

    fn finish(self) -> RetryEval {
        if self.exhausted {
            return RetryEval::Unanalyzable;
        }
        if matches!(self.proven, Some(None)) {
            return RetryEval::Unverified;
        }
        if matches!(self.uncertain, Some(None)) {
            return RetryEval::Unanalyzable;
        }
        match (self.proven, self.uncertain) {
            (Some(Some(p)), Some(Some(u))) if u > p => RetryEval::Unanalyzable,
            (Some(Some(p)), _) => RetryEval::Known(p),
            (None, Some(Some(u))) if u > 0 => RetryEval::Unanalyzable,
            (None, Some(Some(_))) => RetryEval::Known(0),
            _ => RetryEval::Unverified,
        }
    }
}

impl<'ast> Collector<'_, 'ast> {
    /// The highest retry count that `value` can have under `choices`.
    pub(super) fn retry_count_under(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryEval {
        let mut bounds = RetryBounds::default();
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        self.retry_walk(value, choices, false, &mut budget, &mut bounds);
        bounds.finish()
    }

    fn retry_walk(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        uncertain: bool,
        budget: &mut usize,
        bounds: &mut RetryBounds,
    ) {
        match unwrap_ts_wrappers(self.resolve_const(value)) {
            Expression::ConditionalExpression(choice) => {
                match self.compare_condition(&choice.test, choices) {
                    BranchOutcome::Forced(true) => {
                        self.retry_walk(&choice.consequent, choices, uncertain, budget, bounds);
                    }
                    BranchOutcome::Forced(false) => {
                        self.retry_walk(&choice.alternate, choices, uncertain, budget, bounds);
                    }
                    outcome => {
                        if *budget == 0 {
                            bounds.exhausted = true;
                            return;
                        }
                        *budget -= 1;
                        let next_uncertain =
                            uncertain || matches!(outcome, BranchOutcome::Uncomparable);
                        let then_choices = choices.with(Choice::new(&choice.test, true));
                        self.retry_walk(
                            &choice.consequent,
                            &then_choices,
                            next_uncertain,
                            budget,
                            bounds,
                        );
                        let else_choices = choices.with(Choice::new(&choice.test, false));
                        self.retry_walk(
                            &choice.alternate,
                            &else_choices,
                            next_uncertain,
                            budget,
                            bounds,
                        );
                    }
                }
            }
            leaf => bounds.record(retry_count(leaf), uncertain),
        }
    }

    /// Whether any static branch of `value` (following local `const`s under
    /// `choices`) satisfies `predicate`.
    pub(super) fn serial_alternative(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        predicate: &impl Fn(&Expression<'_>) -> bool,
    ) -> SerialMatch {
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        self.serial_walk(value, choices, predicate, false, &mut budget)
    }

    fn serial_walk(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        predicate: &impl Fn(&Expression<'_>) -> bool,
        uncertain: bool,
        budget: &mut usize,
    ) -> SerialMatch {
        match unwrap_ts_wrappers(self.resolve_const(value)) {
            Expression::ConditionalExpression(branch) => {
                match self.compare_condition(&branch.test, choices) {
                    BranchOutcome::Forced(true) => {
                        self.serial_walk(&branch.consequent, choices, predicate, uncertain, budget)
                    }
                    BranchOutcome::Forced(false) => {
                        self.serial_walk(&branch.alternate, choices, predicate, uncertain, budget)
                    }
                    outcome => {
                        if *budget == 0 {
                            return SerialMatch::Unanalyzable;
                        }
                        *budget -= 1;
                        let next_uncertain =
                            uncertain || matches!(outcome, BranchOutcome::Uncomparable);
                        let then_choices = choices.with(Choice::new(&branch.test, true));
                        let left = self.serial_walk(
                            &branch.consequent,
                            &then_choices,
                            predicate,
                            next_uncertain,
                            budget,
                        );
                        if matches!(left, SerialMatch::Serial) {
                            return SerialMatch::Serial;
                        }
                        let else_choices = choices.with(Choice::new(&branch.test, false));
                        let right = self.serial_walk(
                            &branch.alternate,
                            &else_choices,
                            predicate,
                            next_uncertain,
                            budget,
                        );
                        match (left, right) {
                            (SerialMatch::Serial, _) | (_, SerialMatch::Serial) => {
                                SerialMatch::Serial
                            }
                            (SerialMatch::Unanalyzable, _) | (_, SerialMatch::Unanalyzable) => {
                                SerialMatch::Unanalyzable
                            }
                            (SerialMatch::Clean, SerialMatch::Clean) => SerialMatch::Clean,
                        }
                    }
                }
            }
            leaf if predicate(leaf) && uncertain => SerialMatch::Unanalyzable,
            leaf if predicate(leaf) => SerialMatch::Serial,
            _ => SerialMatch::Clean,
        }
    }
}
