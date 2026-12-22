use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::model::{ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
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

pub(super) fn properties(
    walker: &BodyWalker<'_, '_>,
    object: &ObjectExpression<'_>,
) -> Option<Vec<(String, super::body::TrackedBinding)>> {
    let mut fields = Vec::new();
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        let key = prop.key.static_name().filter(|_| !prop.key.is_computed())?;
        if let Some(binding) = resolve_tracked_expr(walker, &prop.value) {
            fields.push((key.as_str()?.to_owned(), binding));
        } else if !matches!(
            unwrap_ts_wrappers(&prop.value),
            Expression::Identifier(_)
                | Expression::StringLiteral(_)
                | Expression::NumericLiteral(_)
                | Expression::BooleanLiteral(_)
        ) {
            return None;
        }
    }
    (!fields.is_empty()).then_some(fields)
}

pub(super) fn library_call<'a>(walker: &mut BodyWalker<'a, '_>, call: &CallExpression<'a>) {
    use super::body::ScopeBinding;
    use oxc_ast::ast::{ArrowFunctionBody, BindingPattern};
    if let [first, second] = call.arguments.as_slice() {
        if let (Some(arg), Some(Expression::ArrowFunctionExpression(callback))) =
            (first.as_expression(), second.as_expression())
        {
            let binding = match unwrap_ts_wrappers(arg) {
                Expression::ObjectExpression(obj) => properties(walker, obj).and_then(|fields| {
                    fields
                        .into_iter()
                        .find(|(k, _)| k == "query")
                        .map(|(_, b)| b)
                }),
                _ => resolve_tracked_expr(walker, arg).map(|mut b| {
                    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = b.origin {
                        b.origin = ExecutorOrigin::ParamProp(i, "query".into());
                    }
                    b
                }),
            };
            if let (Some(binding), [param]) = (binding, callback.params.items.as_slice()) {
                if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                    walker.push_scope();
                    walker.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(binding));
                    if let Some(expr) = callback.body.as_expression() {
                        walker.visit_quiet(expr);
                    } else if let ArrowFunctionBody::FunctionBody(block) = &callback.body {
                        walker.walk_statements(&block.statements);
                    }
                    walker.pop_scope();
                    return;
                }
            }
        }
    }
    for arg in &call.arguments {
        if let Some(expr) = arg.as_expression() {
            walker.visit_quiet(expr);
        } else {
            walker.visit_argument(arg);
        }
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
