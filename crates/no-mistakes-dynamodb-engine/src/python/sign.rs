use super::{
    bindings::{Binding, Scope},
    retry::name,
    syntax::int_literal,
};
use ruff_python_ast::{Expr, Number};
pub(super) fn sign(expr: &Expr, id: Option<&str>, scope: &Scope) -> Option<bool> {
    use ruff_python_ast::Operator;
    match expr {
        Expr::NumberLiteral(l) => match l.value {
            Number::Float(v) if v.is_finite() && v >= 0. => Some(v > 0.),
            _ => int_literal(expr).map(|v| v > 0),
        },
        Expr::Name(_) if id.is_some() && name(expr) == id => Some(false),
        Expr::Name(n) => match scope.get(n.id.as_str()) {
            Some(Binding::IntVar(Some(v))) => Some(*v > 0),
            _ => None,
        },
        Expr::BinOp(b) => match b.op {
            Operator::Pow
                if int_literal(&b.left) == Some(2) && id.is_some() && name(&b.right) == id =>
            {
                Some(true)
            }
            Operator::Mult | Operator::Add => crate::native_retry::combine(
                sign(&b.left, id, scope),
                sign(&b.right, id, scope),
                b.op == Operator::Mult,
            ),
            _ => None,
        },
        Expr::Call(c) if c.arguments.is_empty() => {
            let Expr::Attribute(a) = c.func.as_ref() else {
                return None;
            };
            (a.attr.as_str() == "random"
                && matches!(scope.get(name(&a.value)?), Some(Binding::RandomModule)))
            .then_some(false)
        }
        _ => None,
    }
}
