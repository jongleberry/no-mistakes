use super::RustCollector;
use syn::{Expr, Local, Pat};

pub(super) fn collect_pat_idents(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(pi) => out.push(pi.ident.to_string()),
        Pat::Reference(pr) => collect_pat_idents(&pr.pat, out),
        Pat::Type(pt) => collect_pat_idents(&pt.pat, out),
        Pat::Paren(pp) => collect_pat_idents(&pp.pat, out),
        Pat::Tuple(pt) => {
            for elem in &pt.elems {
                collect_pat_idents(elem, out);
            }
        }
        _ => {}
    }
}

impl<'a> RustCollector<'a> {
    pub(super) fn pat_is_dynamo_client(&self, pat: &Pat, init: Option<&Expr>) -> bool {
        if let Pat::Type(pt) = pat {
            if self.client_ctx.is_dynamo_client_type(&pt.ty) {
                return true;
            }
        }
        init.is_some_and(|expr| self.is_dynamo_client_receiver(expr))
    }

    pub(super) fn record_assign_binding(&mut self, node: &syn::ExprAssign) {
        if let Expr::Path(p) = &*node.left {
            if let Some(id) = p.path.get_ident() {
                let name = id.to_string();
                let is_client = self.is_dynamo_client_receiver(&node.right);
                self.bind_client_var(name.clone(), is_client);
                self.bind_local_vec(
                    name.clone(),
                    super::builder_batch::count_vec_expr(&node.right),
                );
                if !self.try_bind_local_builder(&name, &node.right) {
                    self.bind_local_builder(name, None);
                }
            }
        }
    }

    pub(super) fn bind_closure_inputs<'b>(&mut self, inputs: impl IntoIterator<Item = &'b Pat>) {
        for input in inputs {
            let is_client = self.pat_is_dynamo_client(input, None);
            let mut idents = Vec::new();
            collect_pat_idents(input, &mut idents);
            for ident in idents {
                self.bind_client_var(ident.clone(), is_client);
                self.bind_local_vec(ident.clone(), None);
                self.bind_local_builder(ident, None);
            }
        }
    }

    pub(super) fn prepare_local_bindings(&mut self, node: &Local) -> Option<String> {
        let init_expr = node.init.as_ref().map(|i| &*i.expr);
        let is_client = self.pat_is_dynamo_client(&node.pat, init_expr);
        let mut idents = Vec::new();
        collect_pat_idents(&node.pat, &mut idents);
        let single_ident = (idents.len() == 1).then(|| idents[0].clone());
        let vec_len = init_expr.and_then(super::builder_batch::count_vec_expr);
        for name in idents {
            self.bind_client_var(name.clone(), is_client);
            self.bind_local_vec(
                name.clone(),
                single_ident.as_ref().filter(|s| *s == &name).and(vec_len),
            );
        }
        single_ident
    }

    pub(super) fn invalidate_mutated_vec(&mut self, expr: &Expr) {
        if let Expr::MethodCall(mc) = expr {
            if matches!(
                mc.method.to_string().as_str(),
                "push" | "pop" | "extend" | "clear" | "truncate" | "append" | "retain"
            ) {
                if let Expr::Path(p) = &*mc.receiver {
                    if let Some(id) = p.path.get_ident() {
                        self.bind_local_vec(id.to_string(), None);
                    }
                }
            }
        }
    }
}
