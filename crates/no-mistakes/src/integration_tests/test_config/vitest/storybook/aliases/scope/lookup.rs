use super::super::{config_root, MAX_DEPTH};
use super::frame::LocalValue;
use super::{visitors, Resolved, Scope};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::project_arrays::node_function;
use oxc_ast::ast::Expression;
use std::rc::Rc;

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(in super::super) fn is_local(&self, name: &str) -> bool {
        let mut cur = self.frame.as_deref();
        while let Some(frame) = cur {
            if frame.shadowed.contains(name) {
                return true;
            }
            cur = frame.parent.as_deref();
        }
        false
    }

    pub(in super::super) fn is_config_param(&self, name: &str) -> bool {
        let mut cur = self.frame.as_deref();
        while let Some(frame) = cur {
            if frame.config_param == Some(name) {
                return true;
            }
            if frame.shadowed.contains(name) {
                return false;
            }
            cur = frame.parent.as_deref();
        }
        false
    }

    pub(in super::super) fn lookup_local(&self, name: &str) -> Option<Resolved<'a, 'b, 'c>> {
        let mut cur = self.frame.as_ref();
        while let Some(frame) = cur {
            if let Some(value) = frame.locals.get(name) {
                return Some(match value {
                    LocalValue::Here(e) => Resolved::Expr(
                        e,
                        Self {
                            ctx: self.ctx,
                            frame: Some(Rc::clone(frame)),
                        },
                    ),
                    LocalValue::Bound(e, bound) => Resolved::Expr(
                        e,
                        Self {
                            ctx: self.ctx,
                            frame: bound.clone(),
                        },
                    ),
                    LocalValue::Literal(s) => Resolved::Literal(s.clone()),
                });
            }
            if frame.shadowed.contains(name) {
                return None;
            }
            cur = frame.parent.as_ref();
        }
        None
    }

    pub(in super::super) fn resolve_top(&self, name: &str) -> Option<&'a Expression<'a>> {
        (!self.ctx.reassigned.contains(name))
            .then(|| self.ctx.bindings.get(name).copied())
            .flatten()
    }

    pub(in super::super) fn lookup_ident(&self, name: &str) -> Option<Resolved<'a, 'b, 'c>> {
        if let Some(found) = self.lookup_local(name) {
            return Some(found);
        }
        (!self.is_local(name))
            .then(|| self.resolve_top(name))
            .flatten()
            .map(|e| Resolved::Expr(e, Self::top(self.ctx)))
    }

    pub(in super::super) fn resolve_expr_in_scope(
        &self,
        mut expr: &'a Expression<'a>,
    ) -> Resolved<'a, 'b, 'c> {
        let mut scope = self.clone();
        for _ in 0..MAX_DEPTH {
            let inner = unwrap_ts_wrappers(expr);
            let Expression::Identifier(id) = inner else {
                return Resolved::Expr(inner, scope);
            };
            match scope.lookup_ident(id.name.as_str()) {
                Some(Resolved::Expr(next, next_scope)) => {
                    expr = next;
                    scope = next_scope;
                }
                Some(lit @ Resolved::Literal(_)) => return lit,
                None => return Resolved::Expr(inner, scope),
            }
        }
        Resolved::Expr(unwrap_ts_wrappers(expr), scope)
    }

    pub(in super::super) fn uses_shadowed_name(&self, expr: &Expression<'_>) -> bool {
        self.frame.is_some()
            && visitors::uses_shadowed(expr, |name| {
                self.is_local(name) && !(name == "__dirname" && self.local_module_directory())
            })
    }

    // The module evaluator treats an unbound __dirname as the config folder.
    // Only let it stand in for a local when both denote that same directory.
    fn local_module_directory(&self) -> bool {
        let Some(Resolved::Expr(init, owner)) = self.lookup_local("__dirname") else {
            return false;
        };
        if self.ctx.bindings.contains_key("__dirname") {
            return false;
        }
        if !visitors::uses_shadowed(init, |name| owner.is_local(name)) {
            return config_root(init, owner.ctx).ok().flatten().as_deref()
                == owner.ctx.path.parent();
        }
        let Expression::CallExpression(call) = unwrap_ts_wrappers(init) else {
            return false;
        };
        let [arg] = call.arguments.as_slice() else {
            return false;
        };
        if visitors::uses_shadowed(&call.callee, |name| owner.is_local(name))
            || node_function(&call.callee, owner.ctx) != Some(("path", "dirname"))
            || !arg
                .as_expression()
                .is_some_and(|arg| arg.is_specific_id("__filename"))
        {
            return false;
        }
        let Some(Resolved::Expr(file, file_scope)) = owner.lookup_local("__filename") else {
            return false;
        };
        !visitors::uses_shadowed(file, |name| file_scope.is_local(name))
            && config_root(file, file_scope.ctx).ok().flatten().as_deref()
                == Some(file_scope.ctx.path)
    }
}
