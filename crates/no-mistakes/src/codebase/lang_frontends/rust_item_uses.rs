use super::{name, type_path, Form, Items, Written};
use syn::visit::{self, Visit};
use syn::{Expr, ImplItem};

#[path = "rust_receiver_scopes.rs"]
mod scopes;

pub(super) struct Collector<'a> {
    items: &'a mut Items,
    bindings: Vec<(String, Option<Written>)>,
    generics: Vec<String>,
    context: Written,
}

impl<'a> Collector<'a> {
    pub(super) fn new(items: &'a mut Items) -> Self {
        Self {
            items,
            bindings: Vec::new(),
            generics: Vec::new(),
            context: Written::default(),
        }
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        // Match the block key in rust_test_facts without reprinting the body.
        let start = block.brace_token.span.join().start();
        let saved = self.context.block.replace((start.line, start.column));
        self.scoped(|this| visit::visit_block(this, block));
        self.context.block = saved;
    }
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        self.context.scope.push(name(&m.ident));
        visit::visit_item_mod(self, m);
        self.context.scope.pop();
    }

    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.scoped(|this| visit::visit_item(this, item));
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        self.scoped(|this| visit::visit_impl_item(this, item));
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        self.scoped(|this| visit::visit_trait_item(this, item));
    }

    fn visit_generics(&mut self, generics: &'ast syn::Generics) {
        self.bind_generics(generics);
        visit::visit_generics(self, generics);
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
        self.bind(&local.pat, scopes::initializer_owner(self, local));
    }

    fn visit_pat_type(&mut self, pat: &'ast syn::PatType) {
        self.visit_type(&pat.ty);
        self.bind(&pat.pat, type_path(&pat.ty).map(|p| self.written(p)));
    }

    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        self.bind_ident(pat, None);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        // The impl header is collected before syn visits its generics.
        self.bind_generics(&i.generics);
        if let Some((path, _)) = &i.trait_ {
            let owner = name(&path.segments.last().unwrap().ident);
            for member in &i.items {
                let id = match member {
                    ImplItem::Fn(f) => &f.sig.ident,
                    ImplItem::Const(c) => &c.ident,
                    ImplItem::Type(t) => &t.ident,
                    _ => continue,
                };
                self.items
                    .record(id, Form::Implementation(owner.clone()), self.written(path));
            }
        }
        let owner = type_path(&i.self_ty).map(|p| self.written(p));
        self.bindings.push(("self".into(), owner.clone()));
        self.bindings.push(("Self".into(), owner));
        visit::visit_item_impl(self, i);
    }

    fn visit_type_path(&mut self, ty: &'ast syn::TypePath) {
        self.record_path(&ty.path, ty.qself.as_ref(), false);
        visit::visit_type_path(self, ty);
    }
    fn visit_expr_path(&mut self, p: &'ast syn::ExprPath) {
        self.record_path(&p.path, p.qself.as_ref(), true);
        visit::visit_expr_path(self, p);
    }
    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let written = match call.receiver.as_ref() {
            Expr::Path(p) => self.receiver(&p.path),
            Expr::Struct(s) => Some(self.written(&s.path)),
            _ => None,
        }
        .unwrap_or_default();
        let owner = written.segments.last().cloned();
        self.items
            .record(&call.method, Form::Method(owner), written);
        visit::visit_expr_method_call(self, call);
    }
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.context.absolute = item.leading_colon.is_some();
        self.context.import = true;
        self.visit_use_tree(&item.tree);
        self.context.import = false;
        self.context.absolute = false;
    }
    fn visit_use_tree(&mut self, tree: &'ast syn::UseTree) {
        let id = match tree {
            syn::UseTree::Name(n) => &n.ident,
            syn::UseTree::Rename(r) => &r.ident,
            syn::UseTree::Path(p) => {
                self.context.segments.push(name(&p.ident));
                self.visit_use_tree(&p.tree);
                self.context.segments.pop();
                return;
            }
            _ => return visit::visit_use_tree(self, tree),
        };
        let mut written = self.context.clone();
        written.segments.push(name(id));
        self.record(id, written);
    }
}
