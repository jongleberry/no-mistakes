use super::{name, type_name, Form, Items};
use syn::visit::{self, Visit};
use syn::{Expr, ImplItem, Pat};

pub(super) struct Collector<'a> {
    items: &'a mut Items,
    bindings: Vec<(String, Option<String>)>,
    prefix: Option<String>,
}

impl<'a> Collector<'a> {
    pub(super) fn new(items: &'a mut Items) -> Self {
        Self {
            items,
            bindings: Vec::new(),
            prefix: None,
        }
    }
    fn bind(&mut self, pat: &Pat, owner: Option<String>) {
        match pat {
            Pat::Ident(p) => self.bindings.push((name(&p.ident), owner)),
            Pat::Type(t) => self.bind(&t.pat, type_name(&t.ty)),
            _ => {}
        }
    }
    fn params(&mut self, sig: &syn::Signature) {
        for arg in &sig.inputs {
            if let syn::FnArg::Typed(t) = arg {
                self.bind(&t.pat, type_name(&t.ty));
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        let saved = self.bindings.len();
        visit::visit_block(self, block);
        self.bindings.truncate(saved);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        visit::visit_local(self, local);
        let inferred = local
            .init
            .as_ref()
            .and_then(|init| match init.expr.as_ref() {
                Expr::Struct(s) => s.path.segments.last().map(|s| name(&s.ident)),
                Expr::Path(p) => p.path.segments.last().map(|s| name(&s.ident)),
                _ => None,
            });
        self.bind(&local.pat, inferred);
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        let saved = self.bindings.len();
        self.params(&f.sig);
        visit::visit_item_fn(self, f);
        self.bindings.truncate(saved);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        let saved = self.bindings.len();
        self.params(&f.sig);
        visit::visit_impl_item_fn(self, f);
        self.bindings.truncate(saved);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        if let Some((path, _)) = &i.trait_ {
            let owner = name(&path.segments.last().unwrap().ident);
            for member in &i.items {
                let id = match member {
                    ImplItem::Fn(f) => &f.sig.ident,
                    ImplItem::Const(c) => &c.ident,
                    ImplItem::Type(t) => &t.ident,
                    _ => continue,
                };
                self.items.record(id, Form::Implementation(owner.clone()));
            }
        }
        let saved = self.bindings.len();
        self.bindings.push(("self".into(), type_name(&i.self_ty)));
        self.bindings.push(("Self".into(), type_name(&i.self_ty)));
        visit::visit_item_impl(self, i);
        self.bindings.truncate(saved);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        let mut segments = ty.path.segments.iter().rev();
        if let Some(last) = segments.next() {
            self.items.record(
                &last.ident,
                Form::Path(segments.next().map(|s| name(&s.ident))),
            );
        }
        visit::visit_type_path(self, ty);
    }

    fn visit_expr_path(&mut self, p: &'ast syn::ExprPath) {
        let mut segments = p.path.segments.iter().rev();
        if let Some(last) = segments.next() {
            self.items.record(
                &last.ident,
                Form::Path(segments.next().map(|s| name(&s.ident)).map(|o| {
                    if o == "Self" {
                        self.bindings
                            .iter()
                            .rev()
                            .find(|(n, _)| n == "Self")
                            .and_then(|(_, v)| v.clone())
                            .unwrap_or(o)
                    } else {
                        o
                    }
                })),
            );
        }
        visit::visit_expr_path(self, p);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let owner = match call.receiver.as_ref() {
            Expr::Path(p) => p.path.segments.last().and_then(|s| {
                let n = name(&s.ident);
                self.bindings
                    .iter()
                    .rev()
                    .find(|(key, _)| key == &n)
                    .map_or(Some(n), |(_, value)| value.clone())
            }),
            Expr::Struct(s) => s.path.segments.last().map(|s| name(&s.ident)),
            _ => None,
        };
        self.items.record(&call.method, Form::Method(owner));
        visit::visit_expr_method_call(self, call);
    }

    fn visit_use_tree(&mut self, tree: &'ast syn::UseTree) {
        match tree {
            syn::UseTree::Name(n) => self.items.record(&n.ident, Form::Path(self.prefix.clone())),
            syn::UseTree::Rename(r) => self.items.record(&r.ident, Form::Path(self.prefix.clone())),
            syn::UseTree::Path(p) => {
                let old = self.prefix.replace(name(&p.ident));
                self.visit_use_tree(&p.tree);
                self.prefix = old;
            }
            _ => visit::visit_use_tree(self, tree),
        }
    }
}
