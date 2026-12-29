use super::{name, Collector, Form, Written};
use syn::visit::{self, Visit};
use syn::{Expr, Pat};

impl Collector<'_> {
    pub(super) fn scoped(&mut self, visit: impl FnOnce(&mut Self)) {
        let saved = self.bindings.len();
        let types = self.generics.len();
        visit(self);
        self.bindings.truncate(saved);
        self.generics.truncate(types);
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
        Some(self.written(path))
    }

    pub(super) fn bind_generics(&mut self, generics: &syn::Generics) {
        self.generics
            .extend(generics.type_params().map(|p| name(&p.ident)));
        self.bindings
            .extend(generics.const_params().map(|p| (name(&p.ident), None)));
    }

    pub(super) fn written(&self, path: &syn::Path) -> Written {
        let written = self.context.path(path);
        if !written.absolute
            && written
                .segments
                .first()
                .is_some_and(|n| self.generics.contains(n))
        {
            return Written::default();
        }
        written
    }

    pub(super) fn record_path(&mut self, path: &syn::Path, qself: Option<&syn::QSelf>, expr: bool) {
        // Value bindings shadow bare expressions but never type or module qualifiers.
        let local = qself.is_none()
            && expr
            && path.get_ident().is_some_and(|id| {
                let key = name(id);
                self.bindings.iter().any(|(n, _)| n == &key)
            });
        // In <T>::item syn stores T separately. With <T as Trait>::item
        // the path already starts with Trait.
        let mut written = if let Some(q) = qself.filter(|q| q.position == 0) {
            let mut owner = super::type_path(&q.ty)
                .map(|p| self.written(p))
                .unwrap_or_default();
            if !owner.segments.is_empty() {
                owner
                    .segments
                    .extend(path.segments.iter().map(|s| name(&s.ident)));
            }
            owner
        } else if local {
            Written::default()
        } else {
            self.written(path)
        };
        if written.segments.first().is_some_and(|s| s == "Self") {
            if let Some((_, Some(owner))) = self.bindings.iter().rev().find(|(k, _)| k == "Self") {
                let mut expanded = owner.clone();
                // An unknown Self must not turn Self::member into a bare free name.
                if !expanded.segments.is_empty() {
                    expanded
                        .segments
                        .extend(written.segments.into_iter().skip(1));
                }
                written = expanded;
            }
        }
        let id = &path.segments.last().unwrap().ident;
        if qself.is_some() || (path.segments.len() > 1 && written.segments.is_empty()) {
            let owner = written.segments.iter().rev().nth(1).cloned();
            self.items.record(id, Form::Qualified(owner), written);
        } else {
            self.record(id, written);
        }
    }
    pub(super) fn record(&mut self, id: &syn::Ident, written: Written) {
        let qualifier = written.segments.iter().rev().nth(1).cloned();
        self.items.record(id, Form::Path(qualifier), written);
    }
}
