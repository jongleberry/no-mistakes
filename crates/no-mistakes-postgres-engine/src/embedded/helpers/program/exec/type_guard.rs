//! `typeof` values and the narrowing a type test proves on one path.

use super::super::{Expr, ScalarType};
use super::val::{Path, Text, Val};
use super::Machine;

type Forks = Vec<(Path, Val)>;

impl Machine<'_> {
    /// `typeof value`: exact for a value of known shape, otherwise one unknown type name.
    pub(super) fn eval_typeof(&mut self, inner: &Expr, path: Path) -> Option<Forks> {
        Some(
            self.eval(inner, path)?
                .into_iter()
                .map(|(path, value)| (path, type_name(&value)))
                .collect(),
        )
    }

    /// Tests `typeof name <op> "type"` and narrows `name` on the path where
    /// the type side of the test holds. Other outcomes keep the old value.
    pub(super) fn test_type_guard(
        &mut self,
        guard: &TypeGuard<'_>,
        expr: &Expr,
        path: Path,
    ) -> Option<Vec<(Path, bool)>> {
        let mut out = Vec::new();
        for (path, value) in self.eval(expr, path)? {
            for (mut path, truth) in self.settle(expr, path, &value) {
                let type_side = if guard.negate { !truth } else { truth };
                if type_side {
                    path.narrow_type(guard.name, guard.kind);
                }
                out.push((path, truth));
            }
        }
        Some(out)
    }
}

pub(super) struct TypeGuard<'a> {
    pub(super) name: &'a str,
    pub(super) kind: ScalarType,
    pub(super) negate: bool,
}

/// `typeof name === "string"` or its negation, in either operand order.
pub(super) fn type_guard(expr: &Expr) -> Option<TypeGuard<'_>> {
    let Expr::Eq(left, right, _, negate) = expr else {
        return None;
    };
    let (typeof_side, literal_side) = if matches!(&**left, Expr::Typeof(_)) {
        (&**left, &**right)
    } else {
        (&**right, &**left)
    };
    let Expr::Typeof(inner) = typeof_side else {
        return None;
    };
    let Expr::Ident(name) = &**inner else {
        return None;
    };
    let Expr::Lit(text) = literal_side else {
        return None;
    };
    ScalarType::parse(&text.sql).map(|kind| TypeGuard {
        name,
        kind,
        negate: *negate,
    })
}

fn type_name(value: &Val) -> Val {
    let exact = |name: &str| {
        Val::Str(Text {
            value: name.to_string(),
            prov: None,
        })
    };
    match value {
        Val::Str(_) | Val::TypeName => exact("string"),
        Val::Bool(_) => exact("boolean"),
        Val::Num(_) => exact("number"),
        Val::Null => exact("object"),
        Val::Undef => exact("undefined"),
        Val::Obj(_) | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray => exact("object"),
        Val::Typed(kind) => exact(kind.type_name()),
        Val::Unknown | Val::Scalar | Val::Plain | Val::Hidden(_) | Val::Free => Val::TypeName,
    }
}
