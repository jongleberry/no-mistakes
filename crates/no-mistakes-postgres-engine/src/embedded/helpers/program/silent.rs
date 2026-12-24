//! Proves that a helper leaves the SQL of its caller alone.

use super::{Entry, Expr, Program, Stmt};

impl Program {
    /// Whether no code in the helper can append to a builder or write one into
    /// SQL. A call, and anything that was not lowered, counts as if it could.
    pub fn is_silent(&self) -> bool {
        self.frozen_key.is_none()
            && self.params.iter().all(|param| {
                let fields = param.fields.iter().flatten();
                let defaults = fields.map(|field| &field.default).chain([&param.default]);
                defaults.flatten().all(expr)
            })
            && self.body.iter().all(stmt)
    }
}

fn stmt(statement: &Stmt) -> bool {
    match statement {
        Stmt::Let(_, value) | Stmt::Expr(value) => expr(value),
        Stmt::If(test, then, otherwise) => expr(test) && then.iter().chain(otherwise).all(stmt),
        Stmt::Return(value, _) => value.iter().all(expr),
        Stmt::ForOf(_, iterable, body) => expr(iterable) && body.iter().all(stmt),
        Stmt::Switch(selector, arms, default) => {
            expr(selector) && arms.iter().all(|arm| expr(&arm.value)) && default.iter().all(expr)
        }
        // The caller's query never runs.
        Stmt::Throw => true,
        Stmt::Opaque => false,
    }
}

/// Whether evaluating `value` leaves every builder and SQL text alone.
pub(super) fn expr(value: &Expr) -> bool {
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
        // The receiver of a join is not lowered, so it may append.
        Expr::Sql(..)
        | Expr::RawSql(..)
        | Expr::Append(..)
        | Expr::Call(..)
        | Expr::Join(..)
        | Expr::Opaque => false,
    }
}

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;
