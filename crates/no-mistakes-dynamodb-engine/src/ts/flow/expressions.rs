use super::super::literals::unwrap_ast;
use crate::flow_index::{batch_paths::Path, Binding, FlowIndex};
use oxc_ast::ast::{ConditionalExpression, Expression, LogicalExpression};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashMap;

// Keep read evidence separate by result until all short-circuit successors run.
#[derive(Clone)]
pub(super) struct State {
    mutations: FxHashMap<usize, crate::flow_index::Fields>,
    bindings: Vec<FxHashMap<String, Option<Binding>>>,
    paths: Vec<Path>,
}

#[derive(Default)]
pub(super) struct Outcomes {
    pub(super) truthy: Option<State>,
    falsy: Option<State>,
    nullish: Option<State>,
}

impl FlowIndex {
    pub(super) fn tracks_expression_paths(&self) -> bool {
        self.current.is_some()
            || self.scopes[self.function_base..].iter().any(|scope| {
                scope
                    .values()
                    .any(|binding| binding.is_some_and(Binding::is_response))
            })
    }

    pub(super) fn expression_state(&mut self) -> State {
        State {
            mutations: std::mem::take(&mut self.mutations),
            bindings: std::mem::take(&mut self.scopes),
            paths: self.batch_switch(Vec::new()),
        }
    }

    pub(super) fn install_expression_state(&mut self, state: State) {
        self.mutations = state.mutations;
        self.scopes = state.bindings;
        self.batch_switch(state.paths);
    }

    pub(super) fn join_expression_states(
        &mut self,
        left: Option<State>,
        right: Option<State>,
    ) -> Option<State> {
        let (mut left, mut right) = match (left, right) {
            (Some(left), Some(right)) => (left, right),
            (state, None) | (None, state) => return state,
        };
        for (key, value) in &mut left.mutations {
            value.join(right.mutations.remove(key).unwrap_or_default());
        }
        for (key, value) in right.mutations {
            left.mutations.entry(key).or_default().join(value);
        }
        for (left, right) in left.bindings.iter_mut().zip(right.bindings) {
            for (id, binding) in left.iter_mut() {
                if !right.contains_key(id) {
                    *binding = self.join_response_bindings(*binding, None);
                }
            }
            for (id, binding) in right {
                let common = left.entry(id).or_default();
                if *common != binding {
                    *common = self.join_response_bindings(*common, binding);
                }
            }
        }
        if let Some(batch) = self.batch_paths() {
            let distinct: Vec<_> = right
                .paths
                .into_iter()
                .filter(|path| !left.paths.contains(path))
                .collect();
            batch.live = left.paths;
            batch.join(distinct);
            left.paths = std::mem::take(&mut batch.live);
        }
        Some(left)
    }

    pub(super) fn false_outcome(&mut self, outcomes: &mut Outcomes) -> Option<State> {
        self.join_expression_states(outcomes.falsy.take(), outcomes.nullish.take())
    }

    pub(super) fn finish_expression(&mut self, mut outcome: Outcomes) {
        let falsy = self.false_outcome(&mut outcome);
        if let Some(state) = self.join_expression_states(outcome.truthy, falsy) {
            self.install_expression_state(state);
        }
    }

    pub(super) fn expression_outcomes<'a>(&mut self, expr: &Expression<'a>) -> Outcomes {
        let expr = unwrap_ast(expr);
        match expr {
            Expression::LogicalExpression(expr) => return self.logical_outcomes(expr),
            Expression::ConditionalExpression(expr) => return self.conditional_outcomes(expr),
            _ => self.visit_expression(expr),
        }
        let mut outcomes = Outcomes::default();
        match expr {
            Expression::NullLiteral(_) => outcomes.nullish = Some(self.expression_state()),
            Expression::Identifier(id) if self.timers.global_undefined(id) => {
                outcomes.nullish = Some(self.expression_state());
            }
            Expression::BooleanLiteral(value) => {
                let slot = if value.value {
                    &mut outcomes.truthy
                } else {
                    &mut outcomes.falsy
                };
                *slot = Some(self.expression_state());
            }
            Expression::Identifier(id) if self.body_guard_proves_truth(id.name.as_str()) => {
                outcomes.truthy = Some(self.expression_state());
            }
            _ => {
                let state = self.expression_state();
                outcomes.truthy = Some(state.clone());
                outcomes.falsy = Some(state.clone());
                outcomes.nullish = Some(state);
            }
        }
        outcomes
    }

    fn branch_outcomes<'a>(&mut self, incoming: Option<State>, expr: &Expression<'a>) -> Outcomes {
        if let Some(state) = incoming {
            self.install_expression_state(state);
            self.expression_outcomes(expr)
        } else {
            Outcomes::default()
        }
    }

    fn join_outcomes(&mut self, left: Outcomes, right: Outcomes) -> Outcomes {
        Outcomes {
            truthy: self.join_expression_states(left.truthy, right.truthy),
            falsy: self.join_expression_states(left.falsy, right.falsy),
            nullish: self.join_expression_states(left.nullish, right.nullish),
        }
    }

    pub(super) fn logical_outcomes<'a>(&mut self, expr: &LogicalExpression<'a>) -> Outcomes {
        if let Some(paths) = self.batch_paths() {
            paths.conditional_expression = true;
        }
        let mut left = self.expression_outcomes(&expr.left);
        let evaluate_right = match expr.operator {
            LogicalOperator::And => left.truthy.take(),
            LogicalOperator::Or => self.false_outcome(&mut left),
            LogicalOperator::Coalesce => left.nullish.take(),
        };
        let right = self.branch_outcomes(evaluate_right, &expr.right);
        self.join_outcomes(left, right)
    }

    pub(super) fn conditional_outcomes<'a>(
        &mut self,
        expr: &ConditionalExpression<'a>,
    ) -> Outcomes {
        if let Some(paths) = self.batch_paths() {
            paths.conditional_expression = true;
        }
        let mut test = self.expression_outcomes(&expr.test);
        let left = self.branch_outcomes(test.truthy.take(), &expr.consequent);
        let on_false = self.false_outcome(&mut test);
        let right = self.branch_outcomes(on_false, &expr.alternate);
        self.join_outcomes(left, right)
    }
}
