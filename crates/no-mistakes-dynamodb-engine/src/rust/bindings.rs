use super::RustCollector;
use syn::visit::Visit;
use syn::{Expr, Pat};

pub(super) fn collect_pat_idents(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(pi) => {
            out.push(pi.ident.to_string());
            if let Some((_, sub)) = &pi.subpat {
                collect_pat_idents(sub, out);
            }
        }
        Pat::Slice(slice) => {
            for elem in &slice.elems {
                collect_pat_idents(elem, out);
            }
        }
        Pat::Reference(pr) => collect_pat_idents(&pr.pat, out),
        Pat::Type(pt) => collect_pat_idents(&pt.pat, out),
        Pat::Paren(pp) => collect_pat_idents(&pp.pat, out),
        Pat::Tuple(pt) => {
            for elem in &pt.elems {
                collect_pat_idents(elem, out);
            }
        }
        Pat::TupleStruct(ts) => {
            for elem in &ts.elems {
                collect_pat_idents(elem, out);
            }
        }
        Pat::Struct(st) => {
            for field in &st.fields {
                collect_pat_idents(&field.pat, out);
            }
        }
        Pat::Guard(pg) => collect_pat_idents(&pg.pat, out),
        Pat::Or(po) => {
            for case in &po.cases {
                collect_pat_idents(case, out);
            }
        }
        _ => {}
    }
}

pub(super) fn has_iterator_adapter(chain: &[(&syn::Ident, Vec<&Expr>, usize)]) -> bool {
    chain.iter().any(|(m, _, _)| {
        matches!(
            m.to_string().as_str(),
            "iter" | "into_iter" | "iter_mut" | "par_iter" | "chars" | "bytes" | "lines"
        )
    })
}

pub(super) fn unwrap_return_call_line(mut expr: &Expr) -> Option<usize> {
    for _ in 0..8 {
        match expr {
            Expr::Await(a) => expr = &a.base,
            Expr::Try(t) => expr = &t.expr,
            Expr::Paren(p) => expr = &p.expr,
            Expr::Call(call)
                if call.args.len() == 1
                    && matches!(&*call.func, Expr::Path(p) if p.path.is_ident("Ok")) =>
            {
                expr = call.args.first()?;
            }
            Expr::MethodCall(mc) => {
                let name = mc.method.to_string();
                if matches!(name.as_str(), "send" | "collect") {
                    return Some(mc.method.span().start().line);
                }
                if matches!(
                    name.as_str(),
                    "map_err" | "into" | "context" | "with_context"
                ) {
                    expr = &mc.receiver;
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    None
}

impl RustCollector<'_> {
    pub(super) fn pat_is_dynamo_client(&self, pat: &Pat, init: Option<&Expr>) -> bool {
        if let Pat::Type(pt) = pat {
            if self.client_ctx.is_dynamo_client_type(
                &pt.ty,
                &self.mod_stack,
                &self.block_use_scopes,
            ) {
                return true;
            }
        }
        init.is_some_and(|expr| self.is_dynamo_client_receiver(expr))
    }

    pub(super) fn pat_struct_type(&self, pat: &Pat, init: Option<&Expr>) -> Option<String> {
        if let Pat::Type(pt) = pat {
            if let Some(ty) =
                self.client_ctx
                    .struct_type_name(&pt.ty, &self.mod_stack, &self.block_use_scopes)
            {
                return Some(ty);
            }
        }
        init.and_then(|expr| {
            self.client_ctx.struct_expr_name(
                expr,
                &self.mod_stack,
                &self.block_use_scopes,
                self.current_impl_type.as_deref(),
                &|name| self.lookup_var_struct(name),
            )
        })
    }

    pub(super) fn visit_assign_binding(&mut self, node: &syn::ExprAssign) {
        self.visit_expr(&node.left);
        let builder = self.visit_builder_value(&node.right);
        if let Expr::Path(p) = &*node.left {
            if let Some(id) = p.path.get_ident() {
                let name = id.to_string();
                let is_client = self.is_dynamo_client_receiver(&node.right);
                let struct_ty = self.client_ctx.struct_expr_name(
                    &node.right,
                    &self.mod_stack,
                    &self.block_use_scopes,
                    self.current_impl_type.as_deref(),
                    &|var| self.lookup_var_struct(var),
                );
                self.assign_client_var(&name, is_client);
                self.assign_var_struct(&name, struct_ty);
                self.assign_local_vec(&name, super::builder_batch::count_vec_expr(&node.right));
                self.assign_local_builder(&name, builder);
            }
        }
    }

    pub(super) fn bind_closure_inputs<'b>(&mut self, inputs: impl IntoIterator<Item = &'b Pat>) {
        for input in inputs {
            let is_client = self.pat_is_dynamo_client(input, None);
            let struct_ty = self.pat_struct_type(input, None);
            let mut idents = Vec::new();
            collect_pat_idents(input, &mut idents);
            let single = idents.len() == 1;
            for ident in idents {
                self.bind_client_var(ident.clone(), single && is_client);
                self.bind_var_struct(ident.clone(), single.then(|| struct_ty.clone()).flatten());
                self.bind_local_vec(ident.clone(), None);
                self.bind_local_builder(ident, None);
            }
        }
    }

    pub(super) fn invalidate_mutated_vec(&mut self, expr: &Expr) {
        if let Expr::MethodCall(mc) = expr {
            if matches!(
                mc.method.to_string().as_str(),
                "push" | "pop" | "extend" | "clear" | "truncate" | "append" | "retain"
            ) {
                if let Expr::Path(p) = &*mc.receiver {
                    if let Some(id) = p.path.get_ident() {
                        let name = id.to_string();
                        for scope in self.local_vec_scopes.iter_mut().rev() {
                            if let Some(slot) = scope.get_mut(&name) {
                                *slot = None;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}
