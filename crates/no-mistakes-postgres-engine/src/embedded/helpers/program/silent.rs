//! Proves that a helper leaves the SQL of its caller alone.

use super::{Entry, Expr, Program, Stmt};

impl Program {
    /// Whether no code in the helper can append to a builder or write one into
    /// SQL. A call, and anything that was not lowered, counts as if it could.
    pub fn is_silent(&self) -> bool {
        self.proven(Reader { helper: None })
    }

    /// Whether no code in the helper can append to a builder it is given. Unlike
    /// [`Self::is_silent`], it may copy one into new SQL, so this says nothing
    /// about the value the helper returns. It may also call a function that gets
    /// no builder, such as a logger that gets the text of one.
    pub fn keeps_builders(&self) -> bool {
        self.proven(Reader { helper: Some(self) })
    }

    fn proven(&self, reader: Reader<'_>) -> bool {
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
    Reader { helper: None }.harmless(value)
}

/// `helper` is set when only the builders that it is given matter.
#[derive(Clone, Copy)]
struct Reader<'a> {
    helper: Option<&'a Program>,
}

impl Reader<'_> {
    fn stmt(self, statement: &Stmt) -> bool {
        let expr = |value: &Expr| self.harmless(value);
        let stmt = |statement: &Stmt| self.stmt(statement);
        match statement {
            Stmt::Let(_, value) | Stmt::Expr(value) => expr(value),
            Stmt::If(test, then, otherwise) => expr(test) && then.iter().chain(otherwise).all(stmt),
            Stmt::Return(value, _) => value.iter().all(expr),
            Stmt::ForOf(_, iterable, body) => expr(iterable) && body.iter().all(stmt),
            Stmt::Switch(selector, arms, default) => {
                expr(selector)
                    && arms.iter().all(|arm| expr(&arm.value))
                    && default.iter().all(expr)
            }
            // The caller's query never runs.
            Stmt::Throw => true,
            Stmt::Opaque => false,
        }
    }

    fn harmless(self, value: &Expr) -> bool {
        let expr = |value: &Expr| self.harmless(value);
        match value {
            Expr::Lit(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Undefined
            | Expr::Num
            | Expr::Number(_)
            | Expr::Ident(_) => true,
            Expr::Template(_, holes) => holes.iter().all(|(hole, _)| expr(hole)),
            Expr::Member(object, _) | Expr::Not(object) => expr(object),
            Expr::ComputedMember(left, right)
            | Expr::And(left, right)
            | Expr::Or(left, right)
            | Expr::Nullish(left, right)
            | Expr::Eq(left, right, _, _)
            | Expr::Add(left, right) => expr(left) && expr(right),
            Expr::Object(entries) => entries.iter().all(|entry| match entry {
                Entry::Prop(_, value) | Entry::Spread(value) => expr(value),
            }),
            Expr::Array(items) => items.iter().all(expr),
            Expr::Cond(test, then, otherwise) => expr(test) && expr(then) && expr(otherwise),
            Expr::Sql(_, holes, _) | Expr::RawSql(_, holes) => {
                self.helper.is_some() && holes.iter().all(|(hole, _)| expr(hole))
            }
            // A function or an object that the helper got may be, or hold, a builder.
            Expr::Call(name, args, _) | Expr::Method(name, args) => {
                self.helper.is_some_and(|helper| {
                    !binds(helper, name) && args.iter().all(|arg| self.plain(arg))
                })
            }
            // The receiver of a join is not lowered, so it may append.
            Expr::Append(..) | Expr::Join(..) | Expr::Opaque => false,
        }
    }

    /// Whether `value` is harmless and cannot be or hold a builder.
    fn plain(self, value: &Expr) -> bool {
        let plain = |value: &Expr| self.plain(value);
        self.harmless(value)
            && match value {
                Expr::Ident(name) => self.declared(name, |scalar, _| scalar),
                // The text and the values of a statement are copies.
                Expr::Member(object, key) => match &**object {
                    Expr::Ident(name) if matches!(key.as_str(), "text" | "sql" | "values") => {
                        self.declared(name, |_, builder| builder)
                    }
                    object => plain(object),
                },
                Expr::And(left, right) | Expr::Or(left, right) | Expr::Nullish(left, right) => {
                    plain(left) && plain(right)
                }
                Expr::Cond(_, then, otherwise) => plain(then) && plain(otherwise),
                Expr::Object(entries) => entries.iter().all(|entry| match entry {
                    Entry::Prop(_, value) | Entry::Spread(value) => plain(value),
                }),
                Expr::Array(items) => items.iter().all(plain),
                Expr::ComputedMember(..) | Expr::Sql(..) | Expr::RawSql(..) => false,
                // A string, a number, a boolean, or the result of a call that got
                // no builder.
                _ => true,
            }
    }

    /// Asks `is` whether the parameter `name` is a scalar or a builder.
    fn declared(self, name: &str, is: impl Fn(bool, bool) -> bool) -> bool {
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
        Stmt::ForOf(known, _, body) => known == name || lets(body, name),
        Stmt::If(_, then, otherwise) => lets(then, name) || lets(otherwise, name),
        _ => false,
    })
}

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;
