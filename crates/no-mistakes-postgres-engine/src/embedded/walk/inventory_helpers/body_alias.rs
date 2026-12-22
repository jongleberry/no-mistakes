use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::model::ExecutorOrigin;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};

pub(super) fn bind_parameter(
    pattern: &BindingPattern<'_>,
    index: usize,
    scope: &mut FxHashMap<String, ScopeBinding>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            scope.insert(
                id.name.to_string(),
                ScopeBinding::Tracked(TrackedBinding {
                    origin: ExecutorOrigin::Param(index),
                    callable_only: false,
                }),
            );
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                let Some(key) = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned))
                else {
                    continue;
                };
                if let BindingPattern::BindingIdentifier(id) = &prop.value {
                    scope.insert(
                        id.name.to_string(),
                        ScopeBinding::Tracked(TrackedBinding {
                            origin: ExecutorOrigin::ParamProp(index, key),
                            callable_only: false,
                        }),
                    );
                }
            }
            super::super::resolve::for_each_bound_name(pattern, &mut |name| {
                scope.entry(name.to_owned()).or_insert_with(|| {
                    ScopeBinding::Tracked(TrackedBinding {
                        origin: ExecutorOrigin::ParamUnmodeled(index),
                        callable_only: false,
                    })
                });
            });
        }
        BindingPattern::AssignmentPattern(_) | BindingPattern::ArrayPattern(_) => {
            super::super::resolve::for_each_bound_name(pattern, &mut |name| {
                scope.insert(
                    name.to_owned(),
                    ScopeBinding::Tracked(TrackedBinding {
                        origin: ExecutorOrigin::ParamUnmodeled(index),
                        callable_only: false,
                    }),
                );
            });
        }
    }
}

pub(super) fn resolve_tracked_expr(
    walker: &BodyWalker<'_, '_>,
    expr: &Expression<'_>,
) -> Option<TrackedBinding> {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::Identifier(id) => walker.lookup_tracked(id.name.as_str()).cloned(),
        Expression::StaticMemberExpression(member) if !member.optional => {
            let base = resolve_tracked_expr(walker, &member.object)?;
            match base.origin {
                ExecutorOrigin::Param(idx) if !base.callable_only => Some(TrackedBinding {
                    origin: ExecutorOrigin::ParamProp(idx, member.property.name.to_string()),
                    callable_only: member.property.name == "query",
                }),
                ExecutorOrigin::ParamProp(_, _)
                    if member.property.name == "query" && !base.callable_only =>
                {
                    Some(TrackedBinding {
                        origin: base.origin,
                        callable_only: true,
                    })
                }
                ExecutorOrigin::ParamUnmodeled(idx) => Some(TrackedBinding {
                    origin: ExecutorOrigin::ParamUnmodeled(idx),
                    callable_only: false,
                }),
                _ => None,
            }
        }
        Expression::CallExpression(call) if !call.optional => {
            let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee)
            else {
                return None;
            };
            if member.property.name != "bind" || member.optional {
                return None;
            }
            let target = resolve_tracked_expr(walker, &member.object)?;
            target.callable_only.then_some(target)
        }
        _ => None,
    }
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
