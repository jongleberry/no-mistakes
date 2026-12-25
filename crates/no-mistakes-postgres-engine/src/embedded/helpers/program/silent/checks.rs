//! Scope, binding, callback, and `try` helpers for [`super::Reader`].

use super::args::{binds_param, param_arg, ArgMode, ArgRole};
use super::Reader;
use crate::embedded::helpers::program::{Expr, Program, Stmt};

impl<'a> Reader<'a> {
    pub(super) fn bind_local(&mut self, name: &'a str, value: &'a Expr) -> bool {
        if !self.harmless(value) {
            return false;
        }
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
        let plain_mark = self.plain_locals.len();
        let data_mark = self.data_locals.len();
        if self.callable_plain(iterable) {
            self.plain_locals.push(name);
        } else if self.plain(iterable) {
            self.data_locals.push(name);
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(plain_mark);
        self.data_locals.truncate(data_mark);
        ok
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
        let plain_mark = self.plain_locals.len();
        let data_mark = self.data_locals.len();
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(plain_mark);
        self.data_locals.truncate(data_mark);
        ok
    }

    pub(super) fn scoped_catch(&mut self, param: Option<&'a str>, body: &'a [Stmt]) -> bool {
        let plain_mark = self.plain_locals.len();
        let data_mark = self.data_locals.len();
        let bound_mark = self.extra_bound.len();
        if let Some(name) = param {
            self.plain_locals.push(name);
            self.extra_bound.push(name);
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_locals.truncate(plain_mark);
        self.data_locals.truncate(data_mark);
        self.extra_bound.truncate(bound_mark);
        ok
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
        let plain_mark = self.plain_locals.len();
        let data_mark = self.data_locals.len();
        let bound_mark = self.extra_bound.len();
        let prev = std::mem::replace(&mut self.plain_returns, plain_returns);
        for param in params {
            self.plain_locals.push(param.as_str());
            self.extra_bound.push(param.as_str());
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.plain_returns = prev;
        self.plain_locals.truncate(plain_mark);
        self.data_locals.truncate(data_mark);
        self.extra_bound.truncate(bound_mark);
        ok
    }

    pub(super) fn arg_role_matches(&self, name: &str, wanted: ArgRole) -> bool {
        let Some(helper) = self.helper.filter(|helper| !lets(&helper.body, name)) else {
            return false;
        };
        match self.args {
            ArgMode::Strict => false,
            ArgMode::Potential => binds_param(helper, name),
            ArgMode::CallSite(args) => param_arg(helper, args, name) == wanted,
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
