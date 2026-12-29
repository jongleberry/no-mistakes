use super::super::{literal_retry_count, Collector};
use super::choices::{Choice, Choices};
use super::condition::{BranchOutcome, ChoicesFeasibility};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_syntax::operator::UnaryOperator;

mod serial;
pub(super) use serial::{literal_name, workers};
mod retry_bounds;
mod vitest;
use retry_bounds::RetryBounds;
pub(in super::super) use retry_bounds::RetryEval;

const MAX_CONDITIONAL_BRANCHES: usize = 64;

pub(in super::super) enum SerialMatch {
    Clean,
    Serial,
    Unanalyzable,
    UnknownWorkers,
}

impl SerialMatch {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Serial, _) | (_, Self::Serial) => Self::Serial,
            (Self::Unanalyzable, _) | (_, Self::Unanalyzable) => Self::Unanalyzable,
            (Self::UnknownWorkers, _) | (_, Self::UnknownWorkers) => Self::UnknownWorkers,
            (Self::Clean, Self::Clean) => Self::Clean,
        }
    }
}

impl<'ast> Collector<'_, 'ast> {
    fn enclosing_uncertainty(&self, choices: &Choices<'ast>) -> Option<(bool, bool)> {
        match self.choices_feasibility(choices) {
            ChoicesFeasibility::Impossible => None,
            ChoicesFeasibility::Uncomparable => Some((true, true)),
            ChoicesFeasibility::UncertainContext => Some((false, true)),
            ChoicesFeasibility::Feasible => Some((false, false)),
        }
    }

    pub(super) fn config_retry_count(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryEval {
        let Some(uncertain) = self.enclosing_uncertainty(choices) else {
            return RetryEval::Known(0);
        };
        let mut bounds = RetryBounds::default();
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        self.retry_walk(value, choices, uncertain, &mut budget, &mut bounds);
        bounds.finish()
    }

    fn number_call_arg(&self, call: &'ast CallExpression<'ast>) -> Option<&'ast Expression<'ast>> {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if callee.name != "Number" || self.bindings.symbol(callee).is_some() {
            return None;
        }
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        arg.as_expression()
    }

    fn retry_walk(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        uncertain: (bool, bool),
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
                            bounds.exhaust();
                            return;
                        }
                        *budget -= 1;
                        let next = (
                            uncertain.0
                                || uncertain.1
                                || matches!(outcome, BranchOutcome::Uncomparable),
                            uncertain.1,
                        );
                        let then_c = choices.with(Choice::new(&choice.test, true));
                        self.retry_walk(&choice.consequent, &then_c, next, budget, bounds);
                        let else_c = choices.with(Choice::new(&choice.test, false));
                        self.retry_walk(&choice.alternate, &else_c, next, budget, bounds);
                    }
                }
            }
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryPlus => {
                if *budget == 0 {
                    bounds.exhaust();
                    return;
                }
                *budget -= 1;
                self.retry_walk(&unary.argument, choices, uncertain, budget, bounds);
            }
            Expression::CallExpression(call) => match self.number_call_arg(call) {
                Some(arg) => {
                    if *budget == 0 {
                        bounds.exhaust();
                        return;
                    }
                    *budget -= 1;
                    self.retry_walk(arg, choices, uncertain, budget, bounds);
                }
                None => bounds.record(None, uncertain.0),
            },
            leaf => bounds.record(literal_retry_count(leaf), uncertain.0),
        }
    }

    /// Whether any static branch of `value` (following local `const`s under
    /// `choices`) satisfies `predicate`.
    pub(super) fn serial_alternative(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        predicate: &impl Fn(&Expression<'_>) -> Option<bool>,
    ) -> SerialMatch {
        let Some(uncertain) = self.enclosing_uncertainty(choices) else {
            return SerialMatch::Clean;
        };
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        self.serial_walk(value, choices, predicate, uncertain, &mut budget)
    }

    fn serial_walk(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        predicate: &impl Fn(&Expression<'_>) -> Option<bool>,
        uncertain: (bool, bool),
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
                        let next = (
                            uncertain.0
                                || uncertain.1
                                || matches!(outcome, BranchOutcome::Uncomparable),
                            uncertain.1,
                        );
                        let then_c = choices.with(Choice::new(&branch.test, true));
                        let left =
                            self.serial_walk(&branch.consequent, &then_c, predicate, next, budget);
                        if matches!(left, SerialMatch::Serial) {
                            return SerialMatch::Serial;
                        }
                        let else_c = choices.with(Choice::new(&branch.test, false));
                        left.or(self.serial_walk(
                            &branch.alternate,
                            &else_c,
                            predicate,
                            next,
                            budget,
                        ))
                    }
                }
            }
            leaf => match predicate(leaf) {
                Some(true) if uncertain.0 => SerialMatch::Unanalyzable,
                Some(true) => SerialMatch::Serial,
                Some(false) => SerialMatch::Clean,
                None => SerialMatch::UnknownWorkers,
            },
        }
    }
}
