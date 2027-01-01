//! Proves that a helper leaves the SQL of its caller alone.

mod args;
mod checks;
use super::{Entry, Expr, Program, Stmt};
pub use args::CallArg;
use args::{ArgMode, ArgRole};
impl Program {
    pub fn is_silent(&self) -> bool {
        self.proven(Reader::new(None, ArgMode::Strict))
    }

    /// Whether no code in the helper can append to a builder it is given.
    pub fn keeps_builders(&self) -> bool {
        self.proven(Reader::new(Some(self), ArgMode::Strict))
    }

    pub fn keeps_builders_with(&self, args: &[CallArg]) -> bool {
        self.proven(Reader::new(Some(self), ArgMode::CallSite(args)))
    }
    pub(crate) fn keeps_builders_when_plain(&self) -> bool {
        self.proven(Reader::new(Some(self), ArgMode::Potential))
    }

    fn proven<'a>(&'a self, mut reader: Reader<'a>) -> bool {
        self.frozen_key.is_none()
            && reader.check_defaults(self)
            && self.body.iter().all(|statement| reader.stmt(statement))
    }
}

/// Whether evaluating `value` leaves every builder and SQL text alone.
pub(super) fn expr(value: &Expr) -> bool {
    Reader::new(None, ArgMode::Strict).harmless(value)
}

/// `helper` is set when only the builders that it is given matter.
pub(super) struct Reader<'a> {
    pub(super) helper: Option<&'a Program>,
    pub(super) plain_locals: Vec<&'a str>,
    pub(super) data_locals: Vec<&'a str>,
    pub(super) extra_bound: Vec<(&'a str, bool)>,
    pub(super) unsafe_defaults: Vec<&'a str>,
    pub(super) plain_returns: bool,
    args: ArgMode<'a>,
}

impl<'a> Reader<'a> {
    fn new(helper: Option<&'a Program>, args: ArgMode<'a>) -> Self {
        Self {
            helper,
            plain_locals: Vec::new(),
            data_locals: Vec::new(),
            extra_bound: Vec::new(),
            unsafe_defaults: Vec::new(),
            plain_returns: false,
            args,
        }
    }

    pub(super) fn stmt(&mut self, statement: &'a Stmt) -> bool {
        match statement {
            Stmt::Let(name, value) => self.bind_local(name.as_str(), value),
            Stmt::Destructure(bindings) => bindings
                .iter()
                .all(|(name, value)| self.bind_local(name.as_str(), value)),
            Stmt::Expr(value) => self.harmless(value),
            Stmt::If(test, then, otherwise) => {
                self.harmless(test) && self.scoped_block(then) && self.scoped_block(otherwise)
            }
            Stmt::Return(value, _) => value.iter().all(|value| self.return_ok(value)),
            Stmt::ForOf(name, iterable, body) => self.scoped_for_of(name.as_str(), iterable, body),
            Stmt::Switch(selector, arms, default) => {
                self.harmless(selector)
                    && arms.iter().all(|arm| self.return_ok(&arm.value))
                    && default.iter().all(|value| self.return_ok(value))
            }
            Stmt::Try(try_body, catch_param, catch_body, finally_body) => {
                self.scoped_try(try_body, catch_param.as_deref(), catch_body, finally_body)
            }
            // Neither appends SQL. A throw ends the run and a guard only bounds a length.
            Stmt::LengthGuard(..) | Stmt::Throw => true,
            Stmt::Opaque | Stmt::BoundFilter(_) => false,
        }
    }

    pub(super) fn harmless(&mut self, value: &'a Expr) -> bool {
        match value {
            Expr::Lit(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Undefined
            | Expr::Num
            | Expr::Number(_)
            | Expr::Ident(_)
            | Expr::DateInstance(_)
            | Expr::HasKey(..) => true,
            Expr::Template(_, holes) => holes.iter().all(|(hole, _)| self.harmless(hole)),
            Expr::Member(object, _) | Expr::Not(object) | Expr::Typeof(object) => {
                self.harmless(object)
            }
            Expr::ComputedMember(left, right)
            | Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Nullish(left, right)
            | Expr::Eq(left, right, _, _)
            | Expr::Add(left, right) => self.harmless(left) && self.harmless(right),
            Expr::Object(entries) => entries.iter().all(|entry| match entry {
                Entry::Prop(_, value) | Entry::Spread(value) => self.harmless(value),
            }),
            Expr::Array(items) | Expr::Pure(items) | Expr::ReadOnly(items) => {
                items.iter().all(|item| self.harmless(item))
            }
            Expr::Cond(test, then, otherwise) => {
                self.harmless(test) && self.harmless(then) && self.harmless(otherwise)
            }
            Expr::Sql(_, holes, _) | Expr::RawSql(_, holes) => {
                self.helper.is_some() && holes.iter().all(|(hole, _)| self.harmless(hole))
            }
            Expr::Await(inner) => self.helper.is_some() && self.harmless(inner),
            Expr::Join(_, _, _, receiver) => self.helper.is_some() && self.callable_plain(receiver),
            // A function or an object that the helper got may be, or hold, a builder.
            Expr::Call(name, args, _) => {
                let Some(helper) = self.helper else {
                    return false;
                };
                (!self.is_bound(helper, name) || args::is_safe_callback(&self.extra_bound, name))
                    && args.iter().all(|arg| self.plain(arg))
            }
            Expr::Method(receiver, args) => {
                let Some(helper) = self.helper else {
                    return false;
                };
                (self.callable_plain(receiver) || self.external_receiver(helper, receiver))
                    && args.iter().all(|arg| self.plain(arg))
            }
            Expr::Callback(params, body) => {
                self.helper.is_some() && self.callback_check(params, body, false)
            }
            Expr::Append(..) | Expr::Opaque | Expr::RegexRejection(_) => false,
        }
    }

    /// Whether `value` is harmless and cannot be or hold a builder.
    pub(super) fn plain(&mut self, value: &'a Expr) -> bool {
        self.plain_in(value, false)
    }

    /// Like [`Self::plain`], rejecting call-site data args as callable receivers.
    pub(super) fn callable_plain(&mut self, value: &'a Expr) -> bool {
        self.plain_in(value, true)
    }

    fn plain_in(&mut self, value: &'a Expr, callable: bool) -> bool {
        if !self.harmless(value) {
            return false;
        }
        match value {
            Expr::Ident(name) => {
                self.plain_locals.contains(&name.as_str())
                    || self.declared(name, |scalar, _| scalar)
                    || (!callable
                        && (self.data_locals.contains(&name.as_str())
                            || self.module_name(name)
                            || self.expr_role_matches(value, ArgRole::NoBuilder)))
            }
            // The text and the values of a statement are copies.
            Expr::Member(object, key) if matches!(key.as_str(), "text" | "sql" | "values") => {
                matches!(&**object, Expr::Ident(name) if self.declared(name, |_, builder| builder))
                    || self.expr_role_matches(object, ArgRole::Builder)
                    || self.plain_in(object, callable)
            }
            Expr::Member(object, _) => {
                (!callable && self.expr_role_matches(value, ArgRole::NoBuilder))
                    || self.plain_in(object, callable)
            }
            Expr::ComputedMember(left, right) => {
                self.plain_in(left, callable) && self.plain_in(right, false)
            }
            Expr::And(left, right) | Expr::Or(left, right) | Expr::Nullish(left, right) => {
                self.plain_in(left, callable) && self.plain_in(right, callable)
            }
            Expr::Cond(_, then, otherwise) => {
                self.plain_in(then, callable) && self.plain_in(otherwise, callable)
            }
            Expr::Object(entries) => entries.iter().all(|entry| match entry {
                Entry::Prop(_, value) | Entry::Spread(value) => self.plain_in(value, false),
            }),
            Expr::Array(items) => items.iter().all(|item| self.plain_in(item, false)),
            Expr::Await(inner) => self.plain_in(inner, callable),
            Expr::Callback(params, body) => !callable && self.callback_check(params, body, true),
            Expr::Sql(..) | Expr::RawSql(..) => false,
            _ => true,
        }
    }
}

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;
