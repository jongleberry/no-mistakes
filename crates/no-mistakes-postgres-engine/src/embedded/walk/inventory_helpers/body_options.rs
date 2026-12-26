use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_holder::forward_known;
use super::body_spread::{static_name, Later};
use super::model::{ExecutorSlot, HelperCallee, InventoryEffect};
use super::opened::property;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, MemberExpression, ObjectExpression, ObjectPropertyKind,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn walk_options_object<'a>(
    walker: &mut BodyWalker<'a, '_>,
    obj: &ObjectExpression<'a>,
    arg_index: usize,
    saw_spread: bool,
    call: &CallExpression<'a>,
    callee: &Option<HelperCallee>,
) {
    let forward = |origin, gap, target_slot, passthrough_options| InventoryEffect::ForwardCall {
        origin,
        call_span: (call.span.start, call.span.end),
        gap,
        callee: callee.clone(),
        target_slot,
        passthrough_options,
    };
    let positioned = !saw_spread && !call.optional;
    let target = (arg_index, positioned);
    for (index, prop) in obj.properties.iter().enumerate() {
        if let ObjectPropertyKind::SpreadProperty(spread) = prop {
            let rest = &obj.properties[index + 1..];
            if let Some(tracked) = resolve_tracked_expr(walker, &spread.argument) {
                // The origin cannot say which properties of a member are replaced.
                if property(&tracked.origin).is_some()
                    && walker.later(rest, "query") != Later::Keeps
                {
                    if walker.later(rest, "query") == Later::Unread
                        && super::body_options_spread::later_same_executor(
                            walker,
                            rest,
                            "query",
                            &tracked.origin,
                        )
                    {
                        continue;
                    }
                    walker.mark_unresolved(tracked, call.span);
                    continue;
                }
                walker.helper.effects.push(forward(
                    walker.without_replaced(tracked.origin, rest, true),
                    tracked.gap,
                    ExecutorSlot::Positional(arg_index),
                    true,
                ));
                continue;
            }
            if forward_known(walker, &spread.argument, Some(rest), target, call, callee) {
                continue;
            }
        }
        if let ObjectPropertyKind::ObjectProperty(prop) = prop {
            let key = static_name(&prop.key).filter(|_| positioned);
            if let Some(tracked) = resolve_tracked_expr(walker, &prop.value) {
                if let Some(key) = key {
                    let later = walker.later(&obj.properties[index + 1..], &key);
                    let slot = ExecutorSlot::OptionProperty(arg_index, key);
                    if later != Later::Keeps {
                        walker.leave_slot(call, slot, tracked, later);
                        continue;
                    }
                    walker.helper.effects.push(forward(
                        tracked.origin,
                        tracked.gap,
                        slot,
                        !tracked.callable_only,
                    ));
                    continue;
                }
                if prop.key.is_computed() {
                    walker.visit_property_key(&prop.key);
                }
                walker.mark_unresolved(tracked, call.span);
                continue;
            }
            if let (Some(key), Some(held)) = (key, walker.query_holder(&prop.value)) {
                let later = walker.later(&obj.properties[index + 1..], &key);
                let slot = ExecutorSlot::OptionHolder(arg_index, key);
                if later == Later::Keeps {
                    let effect = forward(held.origin, held.gap, slot, false);
                    walker.helper.effects.push(effect);
                } else {
                    walker.leave_slot(call, slot, held, later);
                }
                walker.visit_other_fields(&prop.value);
                continue;
            }
        }
        walk::walk_object_property_kind(walker, prop);
    }
}

pub(super) fn bind_import(
    walker: &mut BodyWalker<'_, '_>,
    pattern: &oxc_ast::ast::BindingPattern<'_>,
    init: &Expression<'_>,
) -> bool {
    use oxc_ast::ast::BindingPattern;
    let (BindingPattern::ObjectPattern(obj), Expression::AwaitExpression(awaited)) =
        (pattern, unwrap_ts_wrappers(init))
    else {
        return false;
    };
    let Expression::ImportExpression(import) = unwrap_ts_wrappers(&awaited.argument) else {
        return false;
    };
    let Expression::StringLiteral(source) = unwrap_ts_wrappers(&import.source) else {
        return false;
    };
    walker.record_shadowed_pattern(pattern);
    for prop in &obj.properties {
        let BindingPattern::BindingIdentifier(id) = &prop.value else {
            continue;
        };
        let Some(key) = prop.key.static_name().filter(|_| !prop.key.is_computed()) else {
            continue;
        };
        if let Some(name) = key.as_str() {
            walker.bind_in_scope(
                id.name.to_string(),
                super::body::ScopeBinding::Imported(HelperCallee::Imported(
                    no_mistakes_ts_facts::ast::js_literal(source).into_owned(),
                    name.to_owned(),
                )),
            );
        }
    }
    true
}

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn visit_quiet(&mut self, expr: &Expression<'a>) {
        if let Some(MemberExpression::StaticMemberExpression(member)) = expr.get_member_expr() {
            self.visit_quiet(&member.object);
            return;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => self.note_arguments_read(id.name.as_str()),
            Expression::LogicalExpression(l) => {
                self.visit_quiet(&l.left);
                self.visit_quiet(&l.right);
            }
            Expression::ObjectExpression(obj) => {
                for prop in &obj.properties {
                    match prop {
                        ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => {
                            self.visit_quiet(&p.value);
                        }
                        ObjectPropertyKind::SpreadProperty(p) => self.visit_quiet(&p.argument),
                        _ => self.visit_object_property_kind(prop),
                    }
                }
            }
            Expression::ConditionalExpression(c) => {
                self.visit_quiet(&c.test);
                self.visit_quiet(&c.consequent);
                self.visit_quiet(&c.alternate);
            }
            _ => self.visit_expression(expr),
        }
    }
}
