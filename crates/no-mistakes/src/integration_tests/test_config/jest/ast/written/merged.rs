//! Object spans merged into the exported config via `mergeConfig(...)` or `Object.assign(...)`.

use super::super::{assignments, factory, shared, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// Whether the config is exported from a call with several objects, such as
/// `mergeConfig(base, {...})`. No single one of them is the config then.
pub(in super::super) fn merges_objects(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut next = factory::exported_expression(program);
    while let Some(expression) = next {
        let value = unwrap_ts_wrappers(shared::expression_value(expression, bindings));
        let Expression::CallExpression(call) = value else {
            return false;
        };
        let mut arguments = call
            .arguments
            .iter()
            .map(|argument| argument.as_expression());
        next = arguments
            .next()
            .flatten()
            .filter(|_| seen.insert(call.span.start));
        if arguments.flatten().any(|argument| {
            shared::expression_config_object(argument, bindings, &mut BTreeSet::new()).is_some()
        }) {
            return true;
        }
    }
    false
}

pub(super) fn spans(
    program: &Program<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> BTreeSet<u32> {
    let mut spans = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut next = factory::exported_expression(program);
    while let Some(expression) = next {
        let value = unwrap_ts_wrappers(shared::expression_value(expression, bindings));
        let Expression::CallExpression(call) = value else {
            break;
        };
        let mut args = call.arguments.iter().map(|arg| arg.as_expression());
        let first = args
            .next()
            .flatten()
            .filter(|_| seen.insert(call.span.start));
        let mut merged_object = false;
        for arg in args.flatten() {
            merged_object |= record_object_span(arg, bindings, &mut spans);
        }
        if merged_object {
            if let Some(first) = first {
                record_object_span(first, bindings, &mut spans);
            }
        }
        next = first;
    }
    let mut assigned = AssignedObjects {
        names,
        bindings,
        spans: &mut spans,
    };
    assigned.visit_program(program);
    spans
}

struct AssignedObjects<'a, 'b> {
    names: &'a BTreeSet<String>,
    bindings: &'a BTreeMap<String, &'b Expression<'b>>,
    spans: &'a mut BTreeSet<u32>,
}

impl<'a> Visit<'a> for AssignedObjects<'_, '_> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if let Expression::StaticMemberExpression(callee) = unwrap_ts_wrappers(&call.callee) {
            let mut args = call.arguments.iter().map(|arg| arg.as_expression());
            let target = args.next().flatten();
            if callee.object.is_specific_id("Object")
                && callee.property.name == "assign"
                && target.is_some_and(|t| assignments::is_config(t, self.names))
            {
                let rest: Vec<_> = args.flatten().collect();
                if !rest.is_empty() {
                    if let Some(t) = target {
                        record_object_span(t, self.bindings, self.spans);
                    }
                    for arg in rest {
                        record_object_span(arg, self.bindings, self.spans);
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}

/// Whether any spread on `object` may supply `rootDir`: returns `true` for
/// external or computed spreads, or local object spreads with `rootDir`.
pub(super) fn spread_may_set_root_dir(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> bool {
    let mut seen = BTreeSet::new();
    spread_sets_root_dir(object, bindings, &mut seen)
}

fn spread_sets_root_dir(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    seen: &mut BTreeSet<u32>,
) -> bool {
    object.properties.iter().any(|property| {
        let ObjectPropertyKind::SpreadProperty(spread) = property else {
            return false;
        };
        let value = unwrap_ts_wrappers(shared::expression_value(&spread.argument, bindings));
        let Expression::ObjectExpression(spread_obj) = value else {
            return true;
        };
        if !seen.insert(spread_obj.span.start) {
            return false;
        }
        spread_obj.properties.iter().any(|item| {
            item.as_property()
                .and_then(|prop| shared::property_key_name(&prop.key))
                .is_some_and(|key| key == "rootDir")
        }) || spread_sets_root_dir(spread_obj, bindings, seen)
    })
}

fn record_object_span(
    expr: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    spans: &mut BTreeSet<u32>,
) -> bool {
    if let Expression::ObjectExpression(obj) =
        unwrap_ts_wrappers(shared::expression_value(expr, bindings))
    {
        spans.insert(obj.span.start);
        return true;
    }
    false
}
