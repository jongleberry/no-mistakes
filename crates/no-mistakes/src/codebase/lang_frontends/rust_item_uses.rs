use super::{name, type_name, Form, Items};
use syn::visit::{self, Visit};
use syn::{Expr, ImplItem};

#[path = "rust_receiver_scopes.rs"]
mod scopes;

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
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.scoped(|this| visit::visit_block(this, block));
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.scoped(|this| visit::visit_item_fn(this, f));
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.scoped(|this| visit::visit_impl_item_fn(this, f));
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        self.scoped(|this| visit::visit_trait_item_fn(this, f));
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        self.scoped(|this| visit::visit_expr_closure(this, closure));
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(|this| visit::visit_arm(this, arm));
    }

    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.visit_expr(&node.expr);
        self.scoped(|this| {
            this.visit_pat(&node.pat);
            this.visit_block(&node.body);
        });
    }

    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        self.scoped(|this| {
            this.visit_expr(&node.cond);
            this.visit_block(&node.then_branch);
        });
        if let Some((_, branch)) = &node.else_branch {
            self.visit_expr(branch);
        }
    }

    fn visit_expr_while(&mut self, node: &'ast syn::ExprWhile) {
        self.scoped(|this| visit::visit_expr_while(this, node));
    }

    fn visit_expr_let(&mut self, node: &'ast syn::ExprLet) {
        self.visit_expr(&node.expr);
        self.visit_pat(&node.pat);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        // The initializer and let-else branch see the previous binding.
        if let Some(init) = &local.init {
            self.visit_local_init(init);
        }
        self.bind(&local.pat, scopes::initializer_owner(local));
    }

    fn visit_pat_type(&mut self, pat: &'ast syn::PatType) {
        self.visit_type(&pat.ty);
        self.bind(&pat.pat, type_name(&pat.ty));
    }

    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        self.bind_ident(pat, None);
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
