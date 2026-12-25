use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::model::ExecutorOrigin;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, LogicalOperator, MemberExpression};

fn tracked(origin: ExecutorOrigin) -> ScopeBinding {
    ScopeBinding::Tracked(TrackedBinding {
        origin,
        callable_only: false,
    })
}

pub(super) fn bind_parameter(
    pattern: &BindingPattern<'_>,
    index: usize,
    scope: &mut FxHashMap<String, ScopeBinding>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            scope.insert(id.name.to_string(), tracked(ExecutorOrigin::Param(index)));
        }
        BindingPattern::ObjectPattern(obj) => {
            let mut excluded = Vec::new();
            for prop in &obj.properties {
                let Some(key) = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned))
                else {
                    continue;
                };
                excluded.push(key.clone());
                let value = match &prop.value {
                    BindingPattern::AssignmentPattern(default) => &default.left,
                    other => other,
                };
                if let BindingPattern::BindingIdentifier(id) = value {
                    scope.insert(
                        id.name.to_string(),
                        tracked(ExecutorOrigin::ParamProp(index, key)),
                    );
                } else {
                    super::super::resolve::for_each_bound_name(value, &mut |name| {
                        scope.insert(
                            name.to_owned(),
                            tracked(ExecutorOrigin::ParamUnmodeled(index, Some(key.clone()))),
                        );
                    });
                }
            }
            if let Some(rest) = &obj.rest {
                if let BindingPattern::BindingIdentifier(id) = &rest.argument {
                    scope.insert(
                        id.name.to_string(),
                        tracked(ExecutorOrigin::Rest(index, excluded)),
                    );
                }
            }
            super::super::resolve::for_each_bound_name(pattern, &mut |name| {
                scope
                    .entry(name.to_owned())
                    .or_insert_with(|| tracked(ExecutorOrigin::ParamUnmodeled(index, None)));
            });
        }
        BindingPattern::AssignmentPattern(_) | BindingPattern::ArrayPattern(_) => {
            super::super::resolve::for_each_bound_name(pattern, &mut |name| {
                scope.insert(
                    name.to_owned(),
                    tracked(ExecutorOrigin::ParamUnmodeled(index, None)),
                );
            });
        }
    }
}

pub(super) fn resolve_tracked_expr(
    walker: &BodyWalker<'_, '_>,
    expr: &Expression<'_>,
) -> Option<TrackedBinding> {
    if let Some(MemberExpression::StaticMemberExpression(member)) = expr.get_member_expr() {
        if let Some(field) = walker.opened_option_field(member) {
            return Some(field);
        }
        let base = resolve_tracked_expr(walker, &member.object)?;
        let (origin, callable_only) = base
            .origin
            .member(member.property.name.as_str(), base.callable_only)?;
        return Some(TrackedBinding {
            origin,
            callable_only,
        });
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => walker.lookup_tracked(id.name.as_str()).cloned(),
        Expression::LogicalExpression(choice)
            if matches!(
                choice.operator,
                LogicalOperator::Coalesce | LogicalOperator::Or
            ) =>
        {
            let Expression::Identifier(fallback) = unwrap_ts_wrappers(&choice.right) else {
                return None;
            };
            if !walker
                .ctx
                .executor_bindings
                .contains(fallback.name.as_str())
                || walker.lookup_binding(fallback.name.as_str()).is_some()
            {
                return None;
            }
            resolve_tracked_expr(walker, &choice.left)
        }
        Expression::CallExpression(call) if !call.optional => resolve_tracked_bind(walker, call),
        _ => None,
    }
}

fn resolve_tracked_bind(
    walker: &BodyWalker<'_, '_>,
    call: &oxc_ast::ast::CallExpression<'_>,
) -> Option<TrackedBinding> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name != "bind" || member.optional {
        return None;
    }
    let target = resolve_tracked_expr(walker, &member.object)?;
    target.callable_only.then_some(target)
}

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn bind_local_alias(
        &mut self,
        pattern: &BindingPattern<'a>,
        init: &Expression<'a>,
        is_const: bool,
    ) -> bool {
        if !is_const {
            return false;
        }
        let init = unwrap_ts_wrappers(init);
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if let Expression::ObjectExpression(obj) = init {
                    let Some(fields) = self.object_fields(obj) else {
                        let Some(copy) = self.copy_parameter(obj) else {
                            return false;
                        };
                        self.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(copy));
                        return true;
                    };
                    if fields.iter().all(|(_, held)| held.executor().is_none()) {
                        self.visit_other_fields(init);
                    }
                    self.bind_in_scope(id.name.to_string(), ScopeBinding::Options(fields));
                    return true;
                }
                let Some(tracked) = resolve_tracked_expr(self, init) else {
                    return false;
                };
                self.bind_in_scope(id.name.to_string(), ScopeBinding::Tracked(tracked));
                true
            }
            BindingPattern::ObjectPattern(_) | BindingPattern::ArrayPattern(_) => {
                let Expression::Identifier(src) = init else {
                    return false;
                };
                let Some(ExecutorOrigin::Param(param_idx)) = self
                    .lookup_tracked(src.name.as_str())
                    .map(|b| b.origin.clone())
                else {
                    return false;
                };
                if let Some(scope) = self.scopes.last_mut() {
                    bind_parameter(pattern, param_idx, scope);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn record_shadowed_pattern(&mut self, pattern: &BindingPattern<'_>) {
        if self.bind_opened(pattern) {
            return;
        }
        super::super::resolve::for_each_bound_name(pattern, &mut |name| {
            self.bind_in_scope(name.to_owned(), ScopeBinding::Unknown);
        });
    }
}
