//! Scope, binding, callback, and `try` helpers for [`super::Reader`].

use super::Reader;
use crate::embedded::helpers::program::{Expr, Program, Stmt};

impl<'a> Reader<'a> {
    pub(super) fn bind_local(&mut self, name: &'a str, value: &'a Expr) -> bool {
        if !self.harmless(value) {
            return false;
        }
        if self.plain(value) {
            self.plain_locals.push(name);
        }
        true
    }

    pub(super) fn scoped_block(&mut self, body: &'a [Stmt]) -> bool {
        let mark = self.plain_locals.len();
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(mark);
        ok
    }

    pub(super) fn scoped_catch(&mut self, param: Option<&'a str>, body: &'a [Stmt]) -> bool {
        let plain_mark = self.plain_locals.len();
        let bound_mark = self.extra_bound.len();
        if let Some(name) = param {
            self.plain_locals.push(name);
            self.extra_bound.push(name);
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(plain_mark);
        self.extra_bound.truncate(bound_mark);
        ok
    }

    pub(super) fn callback_harmless(&mut self, params: &'a [String], body: &'a [Stmt]) -> bool {
        let plain_mark = self.plain_locals.len();
        let bound_mark = self.extra_bound.len();
        for param in params {
            self.plain_locals.push(param.as_str());
            self.extra_bound.push(param.as_str());
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(plain_mark);
        self.extra_bound.truncate(bound_mark);
        ok
    }

    pub(super) fn callback_returns_plain(
        &mut self,
        params: &'a [String],
        body: &'a [Stmt],
    ) -> bool {
        let plain_mark = self.plain_locals.len();
        let bound_mark = self.extra_bound.len();
        for param in params {
            self.plain_locals.push(param.as_str());
            self.extra_bound.push(param.as_str());
        }
        let ok = self.block_returns_plain(body);
        self.plain_locals.truncate(plain_mark);
        self.extra_bound.truncate(bound_mark);
        ok
    }

    fn block_returns_plain(&mut self, body: &'a [Stmt]) -> bool {
        let plain_mark = self.plain_locals.len();
        let bound_mark = self.extra_bound.len();
        let mut ok = true;
        for statement in body {
            match statement {
                Stmt::Let(name, init) => {
                    if self.plain(init) {
                        self.plain_locals.push(name.as_str());
                    }
                }
                Stmt::Destructure(bindings) => {
                    for (name, init) in bindings {
                        if self.plain(init) {
                            self.plain_locals.push(name.as_str());
                        }
                    }
                }
                Stmt::If(_, then, otherwise) => {
                    ok &= self.block_returns_plain(then) && self.block_returns_plain(otherwise);
                }
                Stmt::ForOf(name, iterable, inner) => {
                    let mark = self.plain_locals.len();
                    if self.plain(iterable) {
                        self.plain_locals.push(name.as_str());
                    }
                    ok &= self.block_returns_plain(inner);
                    self.plain_locals.truncate(mark);
                }
                Stmt::Try(try_body, catch_param, catch_body, finally_body) => {
                    ok &= self.block_returns_plain(try_body);
                    let p_mark = self.plain_locals.len();
                    let b_mark = self.extra_bound.len();
                    if let Some(name) = catch_param {
                        self.plain_locals.push(name.as_str());
                        self.extra_bound.push(name.as_str());
                    }
                    ok &= self.block_returns_plain(catch_body);
                    self.plain_locals.truncate(p_mark);
                    self.extra_bound.truncate(b_mark);
                    ok &= self.block_returns_plain(finally_body);
                }
                Stmt::Switch(_, arms, default) => {
                    ok &= arms.iter().all(|arm| self.plain(&arm.value))
                        && default.iter().all(|value| self.plain(value));
                }
                Stmt::Return(Some(value), _) => ok &= self.plain(value),
                Stmt::Return(None, _) | Stmt::Expr(_) | Stmt::Throw | Stmt::Opaque => {}
            }
            if !ok {
                break;
            }
        }
        self.plain_locals.truncate(plain_mark);
        self.extra_bound.truncate(bound_mark);
        ok
    }

    pub(super) fn external_receiver(&self, helper: &Program, receiver: &Expr) -> bool {
        match receiver {
            Expr::Ident(name) => !self.is_bound(helper, name),
            Expr::Member(object, _) => self.external_receiver(helper, object),
            _ => false,
        }
    }

    pub(super) fn is_bound(&self, helper: &Program, name: &str) -> bool {
        self.extra_bound.contains(&name) || binds(helper, name)
    }

    /// Asks `is` whether the parameter `name` is a scalar or a builder.
    pub(super) fn declared(&self, name: &str, is: impl Fn(bool, bool) -> bool) -> bool {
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

/// Whether `name` is a parameter or a local of the helper.
fn binds(helper: &Program, name: &str) -> bool {
    lets(&helper.body, name)
        || helper.params.iter().any(|param| match &param.fields {
            Some(fields) => fields.iter().any(|field| field.name == name),
            None => param.name == name,
        })
}

fn lets(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|statement| match statement {
        Stmt::Let(known, _) => known == name,
        Stmt::Destructure(bindings) => bindings.iter().any(|(known, _)| known == name),
        Stmt::ForOf(known, _, body) => known == name || lets(body, name),
        Stmt::If(_, then, otherwise) => lets(then, name) || lets(otherwise, name),
        Stmt::Try(try_body, catch_param, catch_body, finally_body) => {
            catch_param.as_deref() == Some(name)
                || lets(try_body, name)
                || lets(catch_body, name)
                || lets(finally_body, name)
        }
        _ => false,
    })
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
