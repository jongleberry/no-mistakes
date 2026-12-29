use super::{name, Collector, Form, Written};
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
    pub(super) fn bind(&mut self, pat: &Pat, owner: Option<Written>) {
        match pat {
            Pat::Ident(id) => self.bind_ident(id, owner),
            Pat::Paren(p) => self.bind(&p.pat, owner),
            _ => self.visit_pat(pat),
        }
    }

    pub(super) fn bind_ident(&mut self, pat: &syn::PatIdent, owner: Option<Written>) {
        self.bindings.push((name(&pat.ident), owner));
        visit::visit_pat_ident(self, pat);
    }
}

pub(super) fn initializer_owner(c: &Collector, local: &syn::Local) -> Option<Written> {
    let path = match local.init.as_ref()?.expr.as_ref() {
        Expr::Struct(s) => &s.path,
        Expr::Path(p) => &p.path,
        _ => return None,
    };
    c.receiver(path)
}

impl Collector<'_> {
    pub(super) fn receiver(&self, path: &syn::Path) -> Option<Written> {
        if let Some(id) = path.get_ident() {
            let n = name(id);
            if let Some((_, owner)) = self.bindings.iter().rev().find(|(k, _)| k == &n) {
                return owner.clone();
            }
        }
        Some(self.context.path(path))
    }

    pub(super) fn record_path(&mut self, path: &syn::Path) {
        let mut written = self.context.path(path);
        if written.segments.first().is_some_and(|s| s == "Self") {
            if let Some((_, Some(owner))) = self.bindings.iter().rev().find(|(k, _)| k == "Self") {
                let mut expanded = owner.clone();
                expanded
                    .segments
                    .extend(written.segments.into_iter().skip(1));
                written = expanded;
            }
        }
        self.record(&path.segments.last().unwrap().ident, written);
    }
    pub(super) fn record(&mut self, id: &syn::Ident, written: Written) {
        let qualifier = written.segments.iter().rev().nth(1).cloned();
        self.items.record(id, Form::Path(qualifier), written);
    }
}
