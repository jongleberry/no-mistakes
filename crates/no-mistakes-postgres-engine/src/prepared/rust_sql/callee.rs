use syn::{Expr, ExprPath, Path};

pub(super) fn path(mut expression: &Expr) -> Option<&Path> {
    while let Expr::Paren(parenthesized) = expression {
        expression = &parenthesized.expr;
    }
    match expression {
        Expr::Path(ExprPath {
            qself: None, path, ..
        }) => Some(path),
        _ => None,
    }
}
