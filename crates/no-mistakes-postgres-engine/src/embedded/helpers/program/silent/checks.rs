//! Scope, binding, callback, and `try` helpers for [`super::Reader`].

use super::args::{binds_param, expr_arg_role, lets, member_root, ArgMode, ArgRole};
use super::Reader;
use crate::embedded::helpers::program::{Expr, Program, Stmt};

impl<'a> Reader<'a> {
    pub(super) fn bind_local(&mut self, name: &'a str, value: &'a Expr) -> bool {
        if !self.harmless(value) {
            return false;
        }
        self.extra_bound.push(name);
        if self.callable_plain(value) {
            self.plain_locals.push(name);
        } else if self.plain(value) {
            self.data_locals.push(name);
        }
        true
    }

    pub(super) fn scoped_for_of(
        &mut self,
        name: &'a str,
        iterable: &'a Expr,
        body: &'a [Stmt],
    ) -> bool {
        if !self.harmless(iterable) {
            return false;
        }
        self.with_scope(|r| {
            r.extra_bound.push(name);
            if r.callable_plain(iterable) {
                r.plain_locals.push(name);
            } else if r.plain(iterable) {
                r.data_locals.push(name);
            }
            body.iter().all(|stmt| r.stmt(stmt))
        })
    }

    pub(super) fn scoped_try(
        &mut self,
        try_body: &'a [Stmt],
        catch_param: Option<&'a str>,
        catch_body: &'a [Stmt],
        finally_body: &'a [Stmt],
    ) -> bool {
        self.helper.is_some()
            && !has_throw(try_body)
            && self.scoped_block(try_body)
            && self.scoped_catch(catch_param, catch_body)
            && self.scoped_block(finally_body)
    }

    pub(super) fn scoped_block(&mut self, body: &'a [Stmt]) -> bool {
        self.with_scope(|r| body.iter().all(|stmt| r.stmt(stmt)))
    }

    pub(super) fn scoped_catch(&mut self, param: Option<&'a str>, body: &'a [Stmt]) -> bool {
        self.with_scope(|r| {
            if let Some(name) = param {
                r.plain_locals.push(name);
                r.extra_bound.push(name);
            }
            body.iter().all(|stmt| r.stmt(stmt))
        })
    }

    pub(super) fn return_ok(&mut self, value: &'a Expr) -> bool {
        if self.plain_returns {
            self.plain(value)
        } else {
            self.harmless(value)
        }
    }

    pub(super) fn callback_check(
        &mut self,
        params: &'a [String],
        body: &'a [Stmt],
        plain_returns: bool,
    ) -> bool {
        self.with_scope(|r| {
            let prev = std::mem::replace(&mut r.plain_returns, plain_returns);
            for param in params {
                r.plain_locals.push(param.as_str());
                r.extra_bound.push(param.as_str());
            }
            let ok = body.iter().all(|stmt| r.stmt(stmt));
            r.plain_returns = prev;
            ok
        })
    }

    fn with_scope<R>(&mut self, body: impl FnOnce(&mut Self) -> R) -> R {
        let (pm, dm, bm) = (
            self.plain_locals.len(),
            self.data_locals.len(),
            self.extra_bound.len(),
        );
        let out = body(self);
        self.plain_locals.truncate(pm);
        self.data_locals.truncate(dm);
        self.extra_bound.truncate(bm);
        out
    }

    pub(super) fn check_defaults(&mut self, helper: &'a Program) -> bool {
        for param in &helper.params {
            for field in param.fields.iter().flatten() {
                if !self.check_default(field.name.as_str(), field.default.as_ref()) {
                    return false;
                }
            }
            if !self.check_default(param.name.as_str(), param.default.as_ref()) {
                return false;
            }
        }
        true
    }

    fn check_default(&mut self, name: &'a str, default: Option<&'a Expr>) -> bool {
        let Some(def) = default else { return true };
        if !self.harmless(def) {
            return false;
        }
        if !self.plain(def) {
            self.unsafe_defaults.push(name);
        }
        true
    }

    pub(super) fn expr_role_matches(&self, expr: &Expr, wanted: ArgRole) -> bool {
        let Some(helper) = self.helper else {
            return false;
        };
        let blocked = |name: &str| {
            lets(&helper.body, name)
                || self.extra_bound.contains(&name)
                || self.unsafe_defaults.contains(&name)
        };
        match self.args {
            ArgMode::Strict => false,
            ArgMode::Potential => member_root(expr).is_some_and(|root| {
                binds_param(helper, root)
                    && !blocked(root)
                    && (wanted != ArgRole::NoBuilder
                        || !matches!(expr, Expr::Ident(name) if self.declared(name, |_, b| b)))
            }),
            ArgMode::CallSite(args) => expr_arg_role(helper, args, expr, &blocked) == Some(wanted),
        }
    }

    pub(super) fn external_receiver(&self, helper: &Program, receiver: &Expr) -> bool {
        match receiver {
            Expr::Ident(name) => !self.is_bound(helper, name),
            Expr::Member(object, _) => self.external_receiver(helper, object),
            _ => false,
        }
    }

    pub(super) fn is_bound(&self, helper: &Program, name: &str) -> bool {
        self.extra_bound.contains(&name) || lets(&helper.body, name) || binds_param(helper, name)
    }

    pub(super) fn declared(&self, name: &str, is: impl Fn(bool, bool) -> bool) -> bool {
        if self.unsafe_defaults.contains(&name) {
            return false;
        }
        let Some(helper) = self.helper.filter(|helper| !lets(&helper.body, name)) else {
            return false;
        };
        helper.params.iter().any(|param| match &param.fields {
            Some(fields) => fields
                .iter()
                .any(|field| field.name == name && is(field.scalar, field.builder)),
            None => param.name == name && is(param.scalar, param.builder),
        })
    }
}

pub(super) fn has_throw(body: &[Stmt]) -> bool {
    body.iter().any(|statement| match statement {
        Stmt::Throw => true,
        Stmt::If(_, then, otherwise) => has_throw(then) || has_throw(otherwise),
        Stmt::ForOf(_, _, inner) => has_throw(inner),
        Stmt::Try(try_body, _, catch_body, finally_body) => {
            has_throw(try_body) || has_throw(catch_body) || has_throw(finally_body)
        }
        _ => false,
    })
}
