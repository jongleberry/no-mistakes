//! The variables in scope. They hide an imported value, but never a type or macro.
use super::Parsed;
use syn::ext::IdentExt;
use syn::visit::{self, Visit};

impl Parsed {
    // A bare identifier may name a constant or a unit constructor. Keep this
    // ambiguity local to barrel traversal, separate from ordinary path uses.
    pub(super) fn record_pattern(&mut self, pat: &syn::PatIdent) {
        let name = pat.ident.unraw().to_string();
        if pat.by_ref.is_none() && pat.mutability.is_none() && pat.subpat.is_none() {
            self.patterns.insert((self.scope.clone(), name.clone()));
        }
        self.locals.push(name);
    }

    pub(super) fn is_local(&self, path: &syn::Path) -> bool {
        if self.locals.is_empty() {
            return false;
        }
        let name = path.get_ident().map(IdentExt::unraw);
        name.is_some_and(|name| self.locals.iter().any(|local| name == local))
    }

    /// Variables bound by `visit` end with it.
    pub(super) fn with_locals(&mut self, visit: impl FnOnce(&mut Self)) {
        let outer = self.locals.len();
        visit(self);
        self.locals.truncate(outer);
    }

    // The initializer, the matched value and the iterated value cannot see the
    // new variables.
    pub(super) fn visit_let(&mut self, local: &syn::Local) {
        if let Some(init) = &local.init {
            visit::visit_local_init(self, init);
        }
        self.visit_pat(&local.pat);
    }

    pub(super) fn visit_condition(&mut self, condition: &syn::ExprLet) {
        self.visit_expr(&condition.expr);
        self.visit_pat(&condition.pat);
    }

    pub(super) fn visit_for(&mut self, l: &syn::ExprForLoop) {
        self.visit_expr(&l.expr);
        self.with_locals(|p| {
            p.visit_pat(&l.pat);
            p.visit_block(&l.body);
        });
    }

    // Variables of the condition reach the first branch, not `else`.
    pub(super) fn visit_if(&mut self, i: &syn::ExprIf) {
        self.with_locals(|p| {
            p.visit_expr(&i.cond);
            p.visit_block(&i.then_branch);
        });
        if let Some((_, other)) = &i.else_branch {
            self.visit_expr(other);
        }
    }
}
