//! Proves that a helper leaves the SQL of its caller alone.

mod checks;

use super::{Entry, Expr, Program, Stmt};

impl Program {
    /// Whether no code in the helper can append to a builder or write one into
    /// SQL. A call, and anything that was not lowered, counts as if it could.
    pub fn is_silent(&self) -> bool {
        self.proven(Reader::new(None))
    }

    /// Whether no code in the helper can append to a builder it is given. Unlike
    /// [`Self::is_silent`], it may copy one into new SQL, so this says nothing
    /// about the value the helper returns. It may also call a function that gets
    /// no builder, such as a logger that gets the text of one.
    pub fn keeps_builders(&self) -> bool {
        self.proven(Reader::new(Some(self)))
    }

    fn proven<'a>(&'a self, mut reader: Reader<'a>) -> bool {
        self.frozen_key.is_none()
            && self.params.iter().all(|param| {
                let fields = param.fields.iter().flatten();
                let defaults = fields.map(|field| &field.default).chain([&param.default]);
                defaults.flatten().all(|value| reader.harmless(value))
            })
            && self.body.iter().all(|statement| reader.stmt(statement))
    }
}

/// Whether evaluating `value` leaves every builder and SQL text alone.
pub(super) fn expr(value: &Expr) -> bool {
    Reader::new(None).harmless(value)
}

/// `helper` is set when only the builders that it is given matter.
pub(super) struct Reader<'a> {
    pub(super) helper: Option<&'a Program>,
    pub(super) plain_locals: Vec<&'a str>,
    pub(super) extra_bound: Vec<&'a str>,
    pub(super) plain_returns: bool,
}

impl<'a> Reader<'a> {
    pub(super) fn new(helper: Option<&'a Program>) -> Self {
        Self {
            helper,
            plain_locals: Vec::new(),
            extra_bound: Vec::new(),
            plain_returns: false,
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
            Stmt::ForOf(name, iterable, body) => {
                if !self.harmless(iterable) {
                    return false;
                }
                let mark = self.plain_locals.len();
                if self.plain(iterable) {
                    self.plain_locals.push(name.as_str());
                }
                let ok = body.iter().all(|stmt| self.stmt(stmt));
                self.plain_locals.truncate(mark);
                ok
            }
            Stmt::Switch(selector, arms, default) => {
                self.harmless(selector)
                    && arms.iter().all(|arm| self.return_ok(&arm.value))
                    && default.iter().all(|value| self.return_ok(value))
            }
            Stmt::Try(try_body, catch_param, catch_body, finally_body) => {
                self.helper.is_some()
                    && !checks::has_throw(try_body)
                    && self.scoped_block(try_body)
                    && self.scoped_catch(catch_param.as_deref(), catch_body)
                    && self.scoped_block(finally_body)
            }
            // The caller's query never runs.
            Stmt::Throw => true,
            Stmt::Opaque => false,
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
            | Expr::Ident(_) => true,
            Expr::Template(_, holes) => holes.iter().all(|(hole, _)| self.harmless(hole)),
            Expr::Member(object, _) | Expr::Not(object) => self.harmless(object),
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
            Expr::Join(_, _, _, receiver) => self.helper.is_some() && self.plain(receiver),
            // A function or an object that the helper got may be, or hold, a builder.
            Expr::Call(name, args, _) => {
                let Some(helper) = self.helper else {
                    return false;
                };
                !self.is_bound(helper, name) && args.iter().all(|arg| self.plain(arg))
            }
            Expr::Method(receiver, args) => {
                let Some(helper) = self.helper else {
                    return false;
                };
                (self.plain(receiver) || self.external_receiver(helper, receiver))
                    && args.iter().all(|arg| self.plain(arg))
            }
            Expr::Callback(params, body) => {
                self.helper.is_some() && self.callback_check(params, body, false)
            }
            Expr::Append(..) | Expr::Opaque => false,
        }
    }

    /// Whether `value` is harmless and cannot be or hold a builder.
    pub(super) fn plain(&mut self, value: &'a Expr) -> bool {
        if !self.harmless(value) {
            return false;
        }
        match value {
            Expr::Ident(name) => {
                self.plain_locals.contains(&name.as_str())
                    || self.declared(name, |scalar, _| scalar)
            }
            // The text and the values of a statement are copies.
            Expr::Member(object, key) => match &**object {
                Expr::Ident(name) if matches!(key.as_str(), "text" | "sql" | "values") => {
                    self.declared(name, |_, builder| builder) || self.plain(object)
                }
                object => self.plain(object),
            },
            Expr::ComputedMember(left, right)
            | Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Nullish(left, right) => self.plain(left) && self.plain(right),
            Expr::Cond(_, then, otherwise) => self.plain(then) && self.plain(otherwise),
            Expr::Object(entries) => entries.iter().all(|entry| match entry {
                Entry::Prop(_, value) | Entry::Spread(value) => self.plain(value),
            }),
            Expr::Array(items) => items.iter().all(|item| self.plain(item)),
            Expr::Await(inner) => self.plain(inner),
            Expr::Callback(params, body) => self.callback_check(params, body, true),
            Expr::Sql(..) | Expr::RawSql(..) => false,
            _ => true,
        }
    }
}

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;
