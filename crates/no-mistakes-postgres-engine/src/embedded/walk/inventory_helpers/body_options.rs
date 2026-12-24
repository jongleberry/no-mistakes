use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::library_built::{built, Literal, Property, Value};
use super::model::{ExecutorSlot, HelperCallee, InventoryEffect};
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
    for prop in &obj.properties {
        if let ObjectPropertyKind::SpreadProperty(spread) = prop {
            if let Some(tracked) = resolve_tracked_expr(walker, &spread.argument) {
                walker.helper.effects.push(InventoryEffect::ForwardCall {
                    origin: tracked.origin,
                    call_span: (call.span.start, call.span.end),
                    callee: callee.clone(),
                    target_slot: ExecutorSlot::Positional(arg_index),
                    passthrough_options: true,
                });
                continue;
            }
            if let Some(literal) = built(walker, &spread.argument) {
                forward_held(walker, &literal, arg_index, saw_spread, call, callee);
                continue;
            }
        }
        if let ObjectPropertyKind::ObjectProperty(prop) = prop {
            if let Some(tracked) = resolve_tracked_expr(walker, &prop.value) {
                let static_key = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned));
                if !saw_spread && !call.optional {
                    if let Some(key) = static_key {
                        walker.helper.effects.push(InventoryEffect::ForwardCall {
                            origin: tracked.origin,
                            call_span: (call.span.start, call.span.end),
                            callee: callee.clone(),
                            target_slot: ExecutorSlot::OptionProperty(arg_index, key),
                            passthrough_options: false,
                        });
                        continue;
                    }
                }
                if prop.key.is_computed() {
                    walker.visit_property_key(&prop.key);
                }
                walker.mark_unresolved(tracked.origin, call.span);
                continue;
            }
        }
        walk::walk_object_property_kind(walker, prop);
    }
}

/// Passes on an object built by an earlier `const`, as if written at the call.
pub(super) fn forward_held(
    walker: &mut BodyWalker<'_, '_>,
    literal: &Literal,
    arg_index: usize,
    saw_spread: bool,
    call: &CallExpression<'_>,
    callee: &Option<HelperCallee>,
) {
    for property in &literal.0 {
        let (origin, target_slot, passthrough_options) = match property {
            Property::Spread(Some(binding), _) => {
                (&binding.origin, ExecutorSlot::Positional(arg_index), true)
            }
            Property::Spread(None, Some(spread)) => {
                forward_held(walker, spread, arg_index, saw_spread, call, callee);
                continue;
            }
            Property::Keyed(key, Value::Executor { binding, .. }) => match key {
                Some(key) if !saw_spread && !call.optional => (
                    &binding.origin,
                    ExecutorSlot::OptionProperty(arg_index, key.clone()),
                    false,
                ),
                _ => {
                    walker.mark_unresolved(binding.origin.clone(), call.span);
                    continue;
                }
            },
            _ => continue,
        };
        walker.helper.effects.push(InventoryEffect::ForwardCall {
            origin: origin.clone(),
            call_span: (call.span.start, call.span.end),
            callee: callee.clone(),
            target_slot,
            passthrough_options,
        });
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
            Expression::Identifier(_) => {}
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
