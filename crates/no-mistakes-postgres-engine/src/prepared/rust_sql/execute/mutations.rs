use std::collections::BTreeSet;
use syn::visit::Visit;
use syn::{Expr, ExprClosure, ImplItemFn, Item, PatIdent, TraitItemFn};

// Destructuring assignments can write several places at once.
struct Targets<'a>(&'a mut BTreeSet<String>);

impl Visit<'_> for Targets<'_> {
    fn visit_expr_index(&mut self, index: &syn::ExprIndex) {
        // Only the indexed collection is written. The index expression is a read.
        self.visit_expr(&index.expr);
    }

    fn visit_expr_path(&mut self, path: &syn::ExprPath) {
        if let Some(ident) = path.path.get_ident() {
            self.0.insert(ident.to_string());
        }
    }
}

#[derive(Default)]
pub(super) struct Names(BTreeSet<String>);
struct Bindings<'a>(&'a mut BTreeSet<String>);
impl Visit<'_> for Bindings<'_> {
    fn visit_pat_ident(&mut self, pattern: &PatIdent) {
        self.0.insert(pattern.ident.to_string());
        syn::visit::visit_pat_ident(self, pattern);
    }
}

#[derive(Default)]
struct MutableBorrow(bool);

impl Visit<'_> for MutableBorrow {
    fn visit_pat_ident(&mut self, pat: &PatIdent) {
        self.0 |= pat.by_ref.is_some() && pat.mutability.is_some();
        syn::visit::visit_pat_ident(self, pat);
    }
}

impl Names {
    // A ref mut pattern borrows the source place before its names enter scope.
    fn pattern_source(&mut self, pat: &syn::Pat, source: &Expr) {
        let mut borrow = MutableBorrow::default();
        borrow.visit_pat(pat);
        if borrow.0 {
            Targets(&mut self.0).visit_expr(source);
        }
    }
}

impl Visit<'_> for Names {
    fn visit_expr_match(&mut self, expr: &syn::ExprMatch) {
        for arm in &expr.arms {
            self.pattern_source(&arm.pat, &expr.expr);
        }
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_local(&mut self, binding: &syn::Local) {
        if let Some(init) = &binding.init {
            self.pattern_source(&binding.pat, &init.expr);
        }
        syn::visit::visit_local(self, binding);
    }

    fn visit_expr_let(&mut self, expr: &syn::ExprLet) {
        self.pattern_source(&expr.pat, &expr.expr);
        syn::visit::visit_expr_let(self, expr);
    }

    fn visit_arm(&mut self, arm: &syn::Arm) {
        let mut local = Self::default();
        syn::visit::visit_arm(&mut local, arm);
        let mut shadowed = BTreeSet::new();
        Bindings(&mut shadowed).visit_pat(&arm.pat);
        self.0.extend(local.0.difference(&shadowed).cloned());
    }

    fn visit_block(&mut self, block: &syn::Block) {
        let mut shadowed = BTreeSet::new();
        for stmt in &block.stmts {
            let mut local = Self::default();
            local.visit_stmt(stmt);
            self.0.extend(local.0.difference(&shadowed).cloned());
            if let syn::Stmt::Local(binding) = stmt {
                Bindings(&mut shadowed).visit_pat(&binding.pat);
            }
        }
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
    pub(super) fn preceding(&mut self, statement: &syn::Stmt) {
        self.visit_stmt(statement);
        if let syn::Stmt::Local(binding) = statement {
            Bindings(&mut self.0).visit_pat(&binding.pat);
        }
    }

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
