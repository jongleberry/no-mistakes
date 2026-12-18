use std::collections::BTreeSet;
use syn::visit::Visit;
use syn::{Expr, ExprClosure, ImplItemFn, Item, PatIdent, TraitItemFn};

// Destructuring assignments can write several places at once.
struct Targets<'a>(&'a mut BTreeSet<String>);

impl Visit<'_> for Targets<'_> {
    fn visit_expr_path(&mut self, path: &syn::ExprPath) {
        if let Some(ident) = path.path.get_ident() {
            self.0.insert(ident.to_string());
        }
    }
}

#[derive(Default)]
pub(super) struct Names(BTreeSet<String>);
impl Visit<'_> for Names {
    fn visit_pat_ident(&mut self, pattern: &PatIdent) {
        self.0.insert(pattern.ident.to_string());
        syn::visit::visit_pat_ident(self, pattern);
    }
    fn visit_expr(&mut self, expr: &Expr) {
        let target = match expr {
            Expr::Assign(assign) => Some(&assign.left),
            Expr::Binary(binary) if super::control::is_compound(&binary.op) => Some(&binary.left),
            Expr::Reference(reference) if reference.mutability.is_some() => Some(&reference.expr),
            _ => None,
        };
        if let Some(place) = target {
            Targets(&mut self.0).visit_expr(place);
        }
        syn::visit::visit_expr(self, expr);
    }
    fn visit_item(&mut self, _: &Item) {}
    fn visit_impl_item_fn(&mut self, _: &ImplItemFn) {}
    fn visit_trait_item_fn(&mut self, _: &TraitItemFn) {}
    fn visit_expr_closure(&mut self, _: &ExprClosure) {}
}

impl Names {
    pub(super) fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub(super) fn affects(&self, expr: &Expr) -> bool {
        match super::place::peel_place(expr) {
            super::place::Place::Name(name) => self.contains(&name.to_string()),
            super::place::Place::Reborrow(inner) => self.affects(inner),
            super::place::Place::Other => false,
        }
    }
}
