use super::super::super::literals::{prop_key_name, unwrap_ast};
use super::replay::BackEdgeReplay;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};
use rustc_hash::FxHashMap;

type Entries = Vec<(Option<String>, Vec<usize>)>;

pub(super) fn replay_exact_key(
    flow: &FlowIndex,
    keys: &FxHashMap<u32, (usize, bool)>,
    expr: &Expression<'_>,
) -> Option<usize> {
    let val = flow.cursor_return_value(expr);
    let Expression::Identifier(id) = unwrap_ast(val) else {
        return None;
    };
    let binding = flow.timers.declaration(id)?;
    let &(call, exact) = keys.get(&binding)?;
    exact.then_some(call)
}

pub(super) fn replay_presence(
    flow: &FlowIndex,
    keys: &FxHashMap<u32, (usize, bool)>,
    test: &Expression<'_>,
) -> Option<(usize, bool)> {
    match unwrap_ast(test) {
        Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
            let (call, present) = replay_presence(flow, keys, &expr.argument)?;
            Some((call, !present))
        }
        Expression::BinaryExpression(expr) => {
            let present = match expr.operator {
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => true,
                BinaryOperator::Equality | BinaryOperator::StrictEquality => false,
                _ => return None,
            };
            let key = if flow.absence_literal(&expr.right) {
                &expr.left
            } else if flow.absence_literal(&expr.left) {
                &expr.right
            } else {
                return None;
            };
            Some((replay_exact_key(flow, keys, key)?, present))
        }
        Expression::CallExpression(call)
            if flow.timers.global(unwrap_ast(&call.callee), "Boolean") =>
        {
            replay_presence(flow, keys, call.arguments.first()?.as_expression()?)
        }
        other => Some((replay_exact_key(flow, keys, other)?, true)),
    }
}

impl BackEdgeReplay<'_> {
    pub(super) fn eval_arg_keys(&mut self, expr: &Expression<'_>) -> Vec<usize> {
        let val = unwrap_ast(expr);
        match val {
            Expression::Identifier(id) => self
                .flow
                .timers
                .declaration(id)
                .and_then(|b| self.state.keys.get(&b))
                .map(|&(call, _)| call)
                .into_iter()
                .collect(),
            Expression::ObjectExpression(obj) => {
                let mut entries = Entries::new();
                self.eval_object_entries(obj, &mut entries);
                entries.into_iter().flat_map(|(_, v)| v).collect()
            }
            Expression::LogicalExpression(logical) => {
                let left = self.eval_arg_keys(&logical.left);
                let tested = replay_presence(self.flow, &self.state.keys, &logical.left);
                let (truthy, falsy) = self.split_test(&logical.left);
                let (run, skip) = match logical.operator {
                    LogicalOperator::And => (truthy, falsy),
                    LogicalOperator::Or | LogicalOperator::Coalesce => (falsy, truthy),
                };
                self.state = run;
                let mut right = self.eval_arg_keys(&logical.right);
                self.state.join_with(skip, &self.tracked);
                match logical.operator {
                    LogicalOperator::Coalesce | LogicalOperator::Or => left,
                    LogicalOperator::And => {
                        right.retain(|&call| tested == Some((call, true)));
                        right
                    }
                }
            }
            Expression::ConditionalExpression(cond) => {
                self.visit_expression(&cond.test);
                let tested = replay_presence(self.flow, &self.state.keys, &cond.test);
                let (truthy, falsy) = self.split_test(&cond.test);
                self.state = truthy;
                let then = self.eval_arg_keys(&cond.consequent);
                let after_then = std::mem::replace(&mut self.state, falsy);
                let other = self.eval_arg_keys(&cond.alternate);
                self.state.join_with(after_then, &self.tracked);
                let mut out: Vec<_> = then
                    .iter()
                    .copied()
                    .filter(|call| other.contains(call) || tested == Some((*call, true)))
                    .collect();
                out.extend(
                    other
                        .into_iter()
                        .filter(|call| tested == Some((*call, false)) && !then.contains(call)),
                );
                out
            }
            _ => {
                self.visit_expression(val);
                Vec::new()
            }
        }
    }

    fn eval_object_entries(&mut self, obj: &ObjectExpression<'_>, entries: &mut Entries) {
        for entry in &obj.properties {
            let (key, value) = match entry {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Expression::ObjectExpression(inner) = unwrap_ast(&spread.argument) {
                        self.eval_object_entries(inner, entries);
                        continue;
                    }
                    (None, Some(&spread.argument))
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if prop.key.is_computed() {
                        self.visit_property_key(&prop.key);
                    }
                    (prop_key_name(&prop.key), Some(&prop.value))
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    if method.key.is_computed() {
                        self.visit_property_key(&method.key);
                    }
                    (prop_key_name(&method.key), None)
                }
            };
            let carried = value.map(|v| self.eval_arg_keys(v));
            match &key {
                Some(name) => entries.retain(|(other, _)| other.as_ref() != Some(name)),
                None => entries.clear(),
            }
            if let Some(carried) = carried {
                entries.push((key, carried));
            }
        }
    }

    pub(super) fn eval_single_key(&mut self, expr: &Expression<'_>) -> Option<(usize, bool)> {
        if let Some(call) = replay_exact_key(self.flow, &self.state.keys, expr) {
            return Some((call, true));
        }
        let carried = self.eval_arg_keys(expr);
        let first = *carried.first()?;
        carried
            .iter()
            .all(|&c| c == first)
            .then_some((first, false))
    }
}
