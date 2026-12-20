use super::super::http_evidence::{static_client_path, NativeHttpCallFact};
use super::rust_match::{
    is_reqwest_client_expr, is_reqwest_client_type, is_reqwest_free_get, lit_str, reqwest_verb,
};
use std::collections::HashSet;
use syn::visit::{self, Visit};
use syn::{ExprCall, ExprMethodCall, FnArg, ItemFn, Pat, Stmt};

pub(crate) fn extract_rust_facts_from_file(parsed: &syn::File) -> Vec<NativeHttpCallFact> {
    let mut visitor = ClientVisitor::default();
    visitor.visit_file(parsed);
    visitor.calls.sort();
    visitor.calls.dedup();
    visitor.calls
}

#[derive(Default)]
struct ClientVisitor {
    clients: HashSet<String>,
    calls: Vec<NativeHttpCallFact>,
}

impl<'ast> Visit<'ast> for ClientVisitor {
    fn visit_item_fn(&mut self, func: &'ast ItemFn) {
        let saved = self.clients.clone();
        self.clients.clear();
        for input in &func.sig.inputs {
            if let FnArg::Typed(pat_ty) = input {
                if is_reqwest_client_type(&pat_ty.ty) {
                    if let Pat::Ident(ident) = pat_ty.pat.as_ref() {
                        self.clients.insert(ident.ident.to_string());
                    }
                }
            }
        }
        visit::visit_block(self, &func.block);
        self.clients = saved;
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if let Stmt::Local(local) = stmt {
            if let Some(init) = &local.init {
                self.visit_expr(&init.expr);
                let (ident, typed_client) = match &local.pat {
                    Pat::Ident(ident) => (Some(&ident.ident), false),
                    Pat::Type(pat_ty) => match pat_ty.pat.as_ref() {
                        Pat::Ident(ident) => {
                            (Some(&ident.ident), is_reqwest_client_type(&pat_ty.ty))
                        }
                        _ => (None, false),
                    },
                    _ => (None, false),
                };
                if let Some(ident) = ident {
                    if typed_client || is_reqwest_client_expr(&init.expr, &self.clients) {
                        self.clients.insert(ident.to_string());
                    } else {
                        self.clients.remove(&ident.to_string());
                    }
                }
                return;
            }
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if is_reqwest_free_get(&call.func) {
            if let Some(url) = call.args.first().and_then(lit_str) {
                if let Some(path) = static_client_path(&url, false) {
                    self.calls.push(NativeHttpCallFact {
                        method: "GET".to_string(),
                        path,
                        line: call.paren_token.span.open().start().line,
                    });
                }
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if let Some(method) = reqwest_verb(&call.method.to_string()) {
            if is_reqwest_client_expr(&call.receiver, &self.clients) {
                if let Some(url) = call.args.first().and_then(lit_str) {
                    if let Some(path) = static_client_path(&url, false) {
                        self.calls.push(NativeHttpCallFact {
                            method: method.to_string(),
                            path,
                            line: call.method.span().start().line,
                        });
                    }
                }
            }
        }
        visit::visit_expr_method_call(self, call);
    }
}
