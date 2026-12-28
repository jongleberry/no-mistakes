use super::{name, Collector};
use syn::visit::{self, Visit};
use syn::{Expr, Pat};

impl Collector<'_> {
    pub(super) fn scoped(&mut self, visit: impl FnOnce(&mut Self)) {
        let saved = self.bindings.len();
        visit(self);
        self.bindings.truncate(saved);
    }

    // Only a direct binding receives the whole value's type. Let syn walk
    // destructuring patterns so each nested identifier shadows independently.
    pub(super) fn bind(&mut self, pat: &Pat, owner: Option<String>) {
        match pat {
            Pat::Ident(id) => self.bind_ident(id, owner),
            Pat::Paren(p) => self.bind(&p.pat, owner),
            _ => self.visit_pat(pat),
        }
    }

    pub(super) fn bind_ident(&mut self, pat: &syn::PatIdent, owner: Option<String>) {
        self.bindings.push((name(&pat.ident), owner));
        visit::visit_pat_ident(self, pat);
    }
}

pub(super) fn initializer_owner(local: &syn::Local) -> Option<String> {
    let path = match local.init.as_ref()?.expr.as_ref() {
        Expr::Struct(s) => &s.path,
        Expr::Path(p) => &p.path,
        _ => return None,
    };
    path.segments.last().map(|s| name(&s.ident))
}
