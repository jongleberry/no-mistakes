use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::model::ExecutorOrigin;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, ChainElement, Expression, LogicalOperator};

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
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => walker.lookup_tracked(id.name.as_str()).cloned(),
        Expression::StaticMemberExpression(member) if !member.optional => {
            let base = resolve_tracked_expr(walker, &member.object)?;
            let (origin, callable_only) = base
                .origin
                .member(member.property.name.as_str(), base.callable_only)?;
            Some(TrackedBinding {
                origin,
                callable_only,
            })
        }
        Expression::LogicalExpression(choice) if choice.operator == LogicalOperator::Coalesce => {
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
            if let Some(binding) = resolve_tracked_expr(walker, &choice.left) {
                return Some(binding);
            }
            let Expression::ChainExpression(chain) = unwrap_ts_wrappers(&choice.left) else {
                return None;
            };
            let ChainElement::StaticMemberExpression(member) = &chain.expression else {
                return None;
            };
            let base = resolve_tracked_expr(walker, &member.object)?;
            let (ExecutorOrigin::Param(index) | ExecutorOrigin::Rest(index, _)) = base.origin
            else {
                return None;
            };
            Some(TrackedBinding {
                origin: ExecutorOrigin::ParamProp(index, member.property.name.to_string()),
                callable_only: true,
            })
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
                    if let Some((key, binding)) = super::body_options::property(self, obj) {
                        self.bind_in_scope(
                            id.name.to_string(),
                            ScopeBinding::Options(key, binding),
                        );
                    } else {
                        return false;
                    }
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
        super::super::resolve::for_each_bound_name(pattern, &mut |name| {
            self.bind_in_scope(name.to_owned(), ScopeBinding::Unknown);
        });
    }
}
