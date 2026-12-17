use syn::{Expr, Type};

pub(super) enum Place<'a> {
    Name(&'a syn::Ident),
    Reborrow(&'a Expr),
    Other,
}

pub(super) fn peel_place(expr: &Expr) -> Place<'_> {
    match peel_paren(expr) {
        Expr::Reference(reference) => Place::Reborrow(&reference.expr),
        Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Deref(_)) => {
            Place::Reborrow(&unary.expr)
        }
        Expr::Path(path) => path
            .path
            .get_ident()
            .map(Place::Name)
            .unwrap_or(Place::Other),
        _ => Place::Other,
    }
}

pub(super) fn peel_try(expr: &Expr) -> &Expr {
    match expr {
        Expr::Try(inner) => peel_try(&inner.expr),
        other => peel_paren(other),
    }
}

pub(super) fn peel_paren(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => peel_paren(&inner.expr),
        other => other,
    }
}

pub(super) fn peel_type(ty: &Type) -> &Type {
    match ty {
        Type::Reference(inner) => peel_type(&inner.elem),
        Type::Paren(inner) => peel_type(&inner.elem),
        other => other,
    }
}
