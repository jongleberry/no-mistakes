use super::super::super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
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

pub(super) fn replay_arg_keys(
    flow: &FlowIndex,
    keys: &FxHashMap<u32, (usize, bool)>,
    expr: &Expression<'_>,
) -> Vec<usize> {
    let val = unwrap_ast(expr);
    match val {
        Expression::Identifier(id) => flow
            .timers
            .declaration(id)
            .and_then(|b| keys.get(&b))
            .map(|&(call, _)| call)
            .into_iter()
            .collect(),
        Expression::ObjectExpression(obj) => {
            let mut entries = Entries::new();
            replay_object_entries(flow, keys, obj, &mut entries);
            entries.into_iter().flat_map(|(_, v)| v).collect()
        }
        Expression::LogicalExpression(logical) => match logical.operator {
            LogicalOperator::Coalesce | LogicalOperator::Or => {
                replay_arg_keys(flow, keys, &logical.left)
            }
            LogicalOperator::And => {
                let tested = replay_presence(flow, keys, &logical.left);
                let mut out = replay_arg_keys(flow, keys, &logical.right);
                out.retain(|&call| tested == Some((call, true)));
                out
            }
        },
        Expression::ConditionalExpression(cond) => {
            let then = replay_arg_keys(flow, keys, &cond.consequent);
            let other = replay_arg_keys(flow, keys, &cond.alternate);
            let tested = replay_presence(flow, keys, &cond.test);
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
        _ => Vec::new(),
    }
}

fn replay_object_entries(
    flow: &FlowIndex,
    keys: &FxHashMap<u32, (usize, bool)>,
    obj: &ObjectExpression<'_>,
    entries: &mut Entries,
) {
    for entry in &obj.properties {
        let (key, value) = match entry {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Expression::ObjectExpression(inner) = unwrap_ast(&spread.argument) {
                    replay_object_entries(flow, keys, inner, entries);
                    continue;
                }
                (None, Some(&spread.argument))
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                (prop_key_name(&prop.key), Some(&prop.value))
            }
            ObjectPropertyKind::MethodProperty(method) => (prop_key_name(&method.key), None),
        };
        match &key {
            Some(name) => entries.retain(|(other, _)| other.as_ref() != Some(name)),
            None => entries.clear(),
        }
        if let Some(value) = value {
            entries.push((key, replay_arg_keys(flow, keys, value)));
        }
    }
}

pub(super) fn replay_single_key(
    flow: &FlowIndex,
    keys: &FxHashMap<u32, (usize, bool)>,
    expr: &Expression<'_>,
) -> Option<(usize, bool)> {
    if let Some(call) = replay_exact_key(flow, keys, expr) {
        return Some((call, true));
    }
    let carried = replay_arg_keys(flow, keys, expr);
    let first = *carried.first()?;
    carried
        .iter()
        .all(|&c| c == first)
        .then_some((first, false))
}
