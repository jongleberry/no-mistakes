use super::body::{BodyWalker, TrackedBinding};
use super::model::ExecutorOrigin;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};

pub(super) fn bind_parameter(
    pattern: &BindingPattern<'_>,
    index: usize,
    tracked: &mut FxHashMap<String, TrackedBinding>,
    shadowed: &mut FxHashSet<String>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            tracked.insert(
                id.name.to_string(),
                TrackedBinding {
                    origin: ExecutorOrigin::Param(index),
                    callable_only: false,
                },
            );
            shadowed.insert(id.name.to_string());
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
                if let BindingPattern::BindingIdentifier(id) = unwrap_pattern(&prop.value) {
                    let name = id.name.to_string();
                    tracked.insert(
                        name.clone(),
                        TrackedBinding {
                            origin: ExecutorOrigin::ParamProp(index, key),
                            callable_only: false,
                        },
                    );
                    shadowed.insert(name);
                }
            }
            if let Some(BindingPattern::BindingIdentifier(id)) =
                obj.rest.as_ref().map(|rest| &rest.argument)
            {
                shadowed.insert(id.name.to_string());
            }
        }
        BindingPattern::AssignmentPattern(a) => bind_parameter(&a.left, index, tracked, shadowed),
        BindingPattern::ArrayPattern(_) => {}
    }
}

pub(super) fn unwrap_pattern<'a>(pattern: &'a BindingPattern<'a>) -> &'a BindingPattern<'a> {
    match pattern {
        BindingPattern::AssignmentPattern(assign) => unwrap_pattern(&assign.left),
        other => other,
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
            if member.property.name == "query" && !base.callable_only {
                let origin = match base.origin {
                    ExecutorOrigin::Param(idx) => ExecutorOrigin::ParamQueryMember(idx),
                    other => other,
                };
                return Some(TrackedBinding {
                    origin,
                    callable_only: true,
                });
            }
            if let ExecutorOrigin::Param(param_idx) = base.origin {
                return Some(TrackedBinding {
                    origin: ExecutorOrigin::ParamProp(param_idx, member.property.name.to_string()),
                    callable_only: false,
                });
            }
            None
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
                if let Some(scope) = self.tracked.last_mut() {
                    scope.insert(id.name.to_string(), tracked);
                }
                self.record_shadowed_name(id.name.as_str());
                true
            }
            BindingPattern::ObjectPattern(obj) => {
                let Expression::Identifier(src) = init else {
                    return false;
                };
                let Some(ExecutorOrigin::Param(param_idx)) = self
                    .lookup_tracked(src.name.as_str())
                    .map(|b| b.origin.clone())
                else {
                    return false;
                };
                for prop in &obj.properties {
                    let Some(key) = prop
                        .key
                        .static_name()
                        .filter(|_| !prop.key.is_computed())
                        .and_then(|name| name.as_str().map(str::to_owned))
                    else {
                        continue;
                    };
                    if let BindingPattern::BindingIdentifier(id) = unwrap_pattern(&prop.value) {
                        if let Some(scope) = self.tracked.last_mut() {
                            scope.insert(
                                id.name.to_string(),
                                TrackedBinding {
                                    origin: ExecutorOrigin::ParamProp(param_idx, key),
                                    callable_only: false,
                                },
                            );
                        }
                        self.record_shadowed_name(id.name.as_str());
                    }
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn record_shadowed_pattern(&mut self, pattern: &BindingPattern<'_>) {
        super::super::resolve::for_each_bound_name(pattern, &mut |name| {
            self.record_shadowed_name(name);
        });
    }

    pub(super) fn record_shadowed_name(&mut self, name: &str) {
        if let Some(shadowed) = self.shadowed_non_fns.last_mut() {
            shadowed.insert(name.to_owned());
        }
    }
}
