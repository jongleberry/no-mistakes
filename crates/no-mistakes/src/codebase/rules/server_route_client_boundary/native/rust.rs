use super::FileFacts;
use std::collections::HashSet;
use syn::visit::{self, Visit};
use syn::{Attribute, Block, Expr, ExprCall, ExprMethodCall, FnArg, ImplItemFn, ItemFn, Pat, Signature, Stmt};

#[path = "rust_helpers.rs"]
mod helpers;
use helpers::{
    is_client_expr, is_client_type, is_router_expr, is_router_type, is_server_route_attr,
    path_strings, scan_use_tree,
};

pub(super) fn extract(source: &str, disabled: bool) -> (FileFacts, Option<String>) {
    let parsed = match syn::parse_file(source) {
        Ok(file) => file,
        Err(error) => {
            return (
                FileFacts {
                    disabled,
                    ..FileFacts::default()
                },
                Some(format!("failed to parse Rust source: {error}")),
            );
        }
    };
    let has_static_routes =
        !crate::codebase::lang_frontends::extract_rust_routes_from_file(&parsed).is_empty();
    let mut visitor = RustBoundaryVisitor::new(&parsed);
    visitor.visit_file(&parsed);
    visitor.client_lines.sort_unstable();
    visitor.client_lines.dedup();
    (
        FileFacts {
            has_server_route_shape: has_static_routes || visitor.has_dynamic_route,
            client_call_lines: visitor.client_lines,
            disabled,
            ..Default::default()
        },
        None,
    )
}

struct RustBoundaryVisitor {
    imports_reqwest_client: bool,
    imports_server_router: bool,
    clients: HashSet<String>,
    routers: HashSet<String>,
    has_dynamic_route: bool,
    client_lines: Vec<usize>,
}

impl RustBoundaryVisitor {
    fn new(file: &syn::File) -> Self {
        let mut imports_reqwest_client = false;
        let mut imports_server_router = false;
        for item in &file.items {
            if let syn::Item::Use(item_use) = item {
                scan_use_tree(
                    &item_use.tree,
                    &mut Vec::new(),
                    &mut imports_reqwest_client,
                    &mut imports_server_router,
                );
            }
        }
        Self {
            imports_reqwest_client,
            imports_server_router,
            clients: HashSet::new(),
            routers: HashSet::new(),
            has_dynamic_route: false,
            client_lines: Vec::new(),
        }
    }
}

impl RustBoundaryVisitor {
    fn visit_fn_like(&mut self, attrs: &[Attribute], sig: &Signature, block: &Block) {
        if attrs
            .iter()
            .any(|attr| is_server_route_attr(attr, self.imports_server_router))
        {
            self.has_dynamic_route = true;
        }
        let saved_clients = self.clients.clone();
        let saved_routers = self.routers.clone();
        self.clients.clear();
        self.routers.clear();
        for input in &sig.inputs {
            if let FnArg::Typed(pat_ty) = input {
                if let Pat::Ident(ident) = pat_ty.pat.as_ref() {
                    if is_client_type(&pat_ty.ty, self.imports_reqwest_client) {
                        self.clients.insert(ident.ident.to_string());
                    } else if is_router_type(&pat_ty.ty, self.imports_server_router) {
                        self.routers.insert(ident.ident.to_string());
                    }
                }
            }
        }
        visit::visit_block(self, block);
        self.clients = saved_clients;
        self.routers = saved_routers;
    }
}

impl<'ast> Visit<'ast> for RustBoundaryVisitor {
    fn visit_item_fn(&mut self, func: &'ast ItemFn) {
        self.visit_fn_like(&func.attrs, &func.sig, &func.block);
    }

    fn visit_impl_item_fn(&mut self, func: &'ast ImplItemFn) {
        self.visit_fn_like(&func.attrs, &func.sig, &func.block);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let saved_clients = self.clients.clone();
        let saved_routers = self.routers.clone();
        visit::visit_block(self, block);
        self.clients = saved_clients;
        self.routers = saved_routers;
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if let Stmt::Local(local) = stmt {
            if let Some(init) = &local.init {
                self.visit_expr(&init.expr);
                let (ident, typed_client, typed_router) = match &local.pat {
                    Pat::Ident(ident) => (Some(&ident.ident), false, false),
                    Pat::Type(pat_ty) => match pat_ty.pat.as_ref() {
                        Pat::Ident(ident) => (
                            Some(&ident.ident),
                            is_client_type(&pat_ty.ty, self.imports_reqwest_client),
                            is_router_type(&pat_ty.ty, self.imports_server_router),
                        ),
                        _ => (None, false, false),
                    },
                    _ => (None, false, false),
                };
                if let Some(ident) = ident {
                    let name = ident.to_string();
                    if typed_client
                        || is_client_expr(&init.expr, &self.clients, self.imports_reqwest_client)
                    {
                        self.clients.insert(name.clone());
                    } else {
                        self.clients.remove(&name);
                    }
                    if typed_router
                        || is_router_expr(&init.expr, &self.routers, self.imports_server_router)
                    {
                        self.routers.insert(name);
                    } else {
                        self.routers.remove(&name);
                    }
                }
                return;
            }
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(p) = call.func.as_ref() {
            let segs = path_strings(&p.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            if matches!(refs.as_slice(), ["reqwest", "get"] | ["reqwest", "blocking", "get"]) {
                self.client_lines
                    .push(call.paren_token.span.open().start().line);
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let method = call.method.to_string();
        if matches!(
            method.as_str(),
            "get" | "post" | "put" | "patch" | "delete" | "head" | "request"
        ) && is_client_expr(&call.receiver, &self.clients, self.imports_reqwest_client)
        {
            self.client_lines.push(call.method.span().start().line);
        }
        if matches!(method.as_str(), "route" | "nest" | "mount" | "service")
            && is_router_expr(&call.receiver, &self.routers, self.imports_server_router)
        {
            self.has_dynamic_route = true;
        }
        visit::visit_expr_method_call(self, call);
    }
}
