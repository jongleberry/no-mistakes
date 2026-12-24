//! Exhaustive Python `Expr` classification shared by DynamoDB and Celery walkers.
use ruff_python_ast::{Comprehension, Expr, Parameters};

/// Action category for every `ruff_python_ast::Expr` variant.
pub enum ExprKind {
    Lambda,
    Comprehension,
    Call,
    Name,
    Named,
    BoolOp,
    If,
    Container,
    Leaf,
}

#[deny(clippy::wildcard_enum_match_arm)]
pub fn classify_expr(expr: &Expr) -> ExprKind {
    match expr {
        Expr::Lambda(_) => ExprKind::Lambda,
        Expr::ListComp(_) | Expr::SetComp(_) | Expr::Generator(_) | Expr::DictComp(_) => {
            ExprKind::Comprehension
        }
        Expr::Call(_) => ExprKind::Call,
        Expr::Name(_) => ExprKind::Name,
        Expr::Named(_) => ExprKind::Named,
        Expr::BoolOp(_) => ExprKind::BoolOp,
        Expr::If(_) => ExprKind::If,
        Expr::BinOp(_)
        | Expr::UnaryOp(_)
        | Expr::Dict(_)
        | Expr::Set(_)
        | Expr::Await(_)
        | Expr::Yield(_)
        | Expr::YieldFrom(_)
        | Expr::Compare(_)
        | Expr::FString(_)
        | Expr::TString(_)
        | Expr::Attribute(_)
        | Expr::Subscript(_)
        | Expr::Starred(_)
        | Expr::List(_)
        | Expr::Tuple(_)
        | Expr::Slice(_) => ExprKind::Container,
        Expr::StringLiteral(_)
        | Expr::BytesLiteral(_)
        | Expr::NumberLiteral(_)
        | Expr::BooleanLiteral(_)
        | Expr::NoneLiteral(_)
        | Expr::EllipsisLiteral(_)
        | Expr::IpyEscapeCommand(_) => ExprKind::Leaf,
    }
}

pub fn as_comprehension(expr: &Expr) -> Option<(&[Comprehension], Option<&Expr>, &Expr)> {
    match expr {
        Expr::ListComp(c) => Some((&c.generators, None, &c.elt)),
        Expr::SetComp(c) => Some((&c.generators, None, &c.elt)),
        Expr::Generator(c) => Some((&c.generators, None, &c.elt)),
        Expr::DictComp(c) => Some((&c.generators, c.key.as_deref(), &c.value)),
        _ => None,
    }
}

pub fn visit_defaults<'a>(params: Option<&'a Parameters>, mut f: impl FnMut(&'a Expr)) {
    if let Some(params) = params {
        for default in params
            .iter_non_variadic_params()
            .filter_map(|p| p.default.as_deref())
        {
            f(default);
        }
    }
}
