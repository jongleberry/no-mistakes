use syn::visit::{self, Visit};
use syn::{Expr, Pat, PatIdent};

pub(super) fn pat_names(pat: &Pat) -> Vec<String> {
    let mut collector = PatNames::default();
    collector.visit_pat(pat);
    collector.names
}

#[derive(Default)]
struct PatNames {
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for PatNames {
    fn visit_pat_ident(&mut self, node: &'ast PatIdent) {
        self.names.push(node.ident.to_string());
        visit::visit_pat_ident(self, node);
    }
}

pub(super) fn unwrap_parens(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(inner) = expr {
        expr = &inner.expr;
    }
    expr
}

pub(super) fn expr_callee(expr: &Expr) -> Option<String> {
    match unwrap_parens(expr) {
        Expr::Path(path) => Some(
            path.path
                .segments
                .iter()
                .map(|seg| seg.ident.to_string())
                .collect::<Vec<_>>()
                .join("::"),
        ),
        Expr::Field(field) => match &field.member {
            syn::Member::Named(ident) => Some(format!("{}.{ident}", expr_callee(&field.base)?)),
            syn::Member::Unnamed(_) => None,
        },
        _ => None,
    }
}
