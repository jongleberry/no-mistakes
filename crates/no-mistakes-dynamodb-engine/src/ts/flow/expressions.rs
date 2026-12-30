use super::super::literals::unwrap_ast;
use crate::flow_index::{batch_paths::Path, Binding, FlowIndex};
use oxc_ast::ast::{ConditionalExpression, Expression, LogicalExpression};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashMap;

// Keep read evidence separate by result until all short-circuit successors run.
#[derive(Clone)]
pub(super) struct State {
    pub(super) mutations: FxHashMap<usize, crate::flow_index::Fields>,
    pub(super) bindings: Vec<FxHashMap<String, Option<Binding>>>,
    paths: Vec<Path>,
    pub(super) items: Vec<Binding>,
}

#[derive(Default)]
pub(super) struct Outcomes {
    pub(super) truthy: Option<State>,
    falsy: Option<State>,
    nullish: Option<State>,
}

impl FlowIndex {
    pub(super) fn expression_state(&mut self) -> State {
        State {
            mutations: std::mem::take(&mut self.mutations),
            bindings: std::mem::take(&mut self.scopes),
            paths: self.batch_switch(Vec::new()),
            items: Vec::new(),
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
        left.items.extend(right.items);
        Some(left)
    }

    pub(super) fn false_outcome(&mut self, outcomes: &mut Outcomes) -> Option<State> {
        self.join_expression_states(outcomes.falsy.take(), outcomes.nullish.take())
    }

    pub(super) fn expression_value(
        &mut self,
        expr: &Expression<'_>,
        capture_items: bool,
    ) -> Outcomes {
        let expr = unwrap_ast(expr);
        match expr {
            Expression::LogicalExpression(expr) => {
                return self.logical_outcomes(expr, capture_items)
            }
            Expression::ConditionalExpression(expr) => {
                return self.conditional_outcomes(expr, capture_items)
            }
            _ => self.visit_expression(expr),
        }
        let items = capture_items
            .then(|| self.return_binding(expr))
            .flatten()
            .filter(|binding| matches!(binding, Binding::SavedItems(_)));
        let presence = self.presence_test(expr);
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
                let mut state = self.expression_state();
                state.items.extend(items);
                outcomes.truthy = Some(state);
            }
            _ => {
                let mut state = self.expression_state();
                outcomes.falsy = Some(state.clone());
                outcomes.nullish = Some(state.clone());
                // An Items array can only be the value on a truthy outcome.
                state.items.extend(items);
                outcomes.truthy = Some(state);
            }
        }
        if let Some((call, present)) = presence {
            let absent = if present {
                [outcomes.falsy.as_mut(), outcomes.nullish.as_mut()]
            } else {
                [outcomes.truthy.as_mut(), None]
            };
            for state in absent.into_iter().flatten() {
                state.mutations.entry(call).or_default().cursor_absent = true;
            }
        }
        outcomes
    }
    fn branch_outcomes(
        &mut self,
        incoming: Option<State>,
        expr: &Expression<'_>,
        capture_items: bool,
    ) -> Outcomes {
        if let Some(state) = incoming {
            self.install_expression_state(state);
            self.expression_value(expr, capture_items)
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

    pub(super) fn logical_outcomes(
        &mut self,
        expr: &LogicalExpression<'_>,
        capture_items: bool,
    ) -> Outcomes {
        if let Some(paths) = self.batch_paths() {
            paths.conditional_expression = true;
        }
        let mut left = self.expression_value(&expr.left, capture_items);
        let evaluate_right = match expr.operator {
            LogicalOperator::And => left.truthy.take(),
            LogicalOperator::Or => self.false_outcome(&mut left),
            LogicalOperator::Coalesce => left.nullish.take(),
        };
        let right = self.branch_outcomes(evaluate_right, &expr.right, capture_items);
        self.join_outcomes(left, right)
    }

    pub(super) fn conditional_outcomes(
        &mut self,
        expr: &ConditionalExpression<'_>,
        capture_items: bool,
    ) -> Outcomes {
        if let Some(paths) = self.batch_paths() {
            paths.conditional_expression = true;
        }
        let mut test = self.expression_value(&expr.test, false);
        let left = self.branch_outcomes(test.truthy.take(), &expr.consequent, capture_items);
        let on_false = self.false_outcome(&mut test);
        let right = self.branch_outcomes(on_false, &expr.alternate, capture_items);
        self.join_outcomes(left, right)
    }
}
