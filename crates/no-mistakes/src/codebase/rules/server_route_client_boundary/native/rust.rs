use super::{FileFacts, Receiver};
use std::collections::HashSet;
use syn::visit::{self, Visit};
use syn::{Attribute, Block, Expr, ExprCall, ExprMethodCall, FnArg, ImplItemFn, ItemFn, Pat, Signature, Stmt};

#[path = "rust_bindings.rs"]
mod bindings;
#[path = "rust_helpers.rs"]
mod helpers;
use helpers::{
    is_client_expr, is_client_type, is_router_expr, is_router_type, is_server_route_attr, path_strings,
    scan_use_tree,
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
    let has_static_routes = !crate::codebase::lang_frontends::extract_rust_routes_from_file(&parsed).is_empty();
    let mut visitor = RustBoundaryVisitor::new(&parsed);
    visitor.visit_file(&parsed);
    visitor.client_lines.sort_unstable();
    visitor.client_lines.dedup();
    let error = visitor.unresolved.first().map(|(_, reason)| reason.clone());
    (
        FileFacts {
            unresolved_route: visitor.unresolved_route,
            unresolved_receivers: visitor.unresolved,
            has_server_route_shape: has_static_routes || visitor.has_dynamic_route,
            client_call_lines: visitor.client_lines,
            disabled,
            ..Default::default()
        },
        error,
    )
}

struct RustBoundaryVisitor {
    imports_reqwest_client: bool,
    imports_server_router: bool,
    unresolved_route: bool,
    unresolved: Vec<(usize, String)>,
    names: Names,
    has_dynamic_route: bool,
    client_lines: Vec<usize>,
}

#[derive(Default, Clone)]
struct Names {
    declared: HashSet<String>,
    clients: HashSet<String>,
    routers: HashSet<String>,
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
            names: Names::default(),
            unresolved_route: false,
            unresolved: Vec::new(),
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
        let saved = std::mem::take(&mut self.names);
        for input in &sig.inputs {
            if let FnArg::Typed(pat) = input {
                self.bind(&pat.pat, Some(&pat.ty), None);
            }
        }
        visit::visit_block(self, block);
        self.names = saved;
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
        let saved = self.names.clone();
        visit::visit_block(self, block);
        self.names = saved;
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        let saved = self.names.clone();
        for pat in &closure.inputs {
            self.bind(pat, None, None);
        }
        visit::visit_expr_closure(self, closure);
        self.names = saved;
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        visit::visit_stmt(self, stmt);
        if let Stmt::Local(local) = stmt {
            self.bind(&local.pat, None, local.init.as_ref().map(|i| i.expr.as_ref()));
        }
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(p) = call.func.as_ref() {
            let segs = path_strings(&p.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            if matches!(refs.as_slice(), ["reqwest", "get"] | ["reqwest", "blocking", "get"]) {
                self.client_lines.push(call.paren_token.span.open().start().line);
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let method = call.method.to_string();
        let router = matches!(method.as_str(), "route" | "nest" | "mount" | "service");
        if router
            || matches!(
                method.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "head" | "request"
            )
        {
            let line = call.method.span().start().line;
            let known = if router {
                is_router_expr(&call.receiver, &self.names.routers, self.imports_server_router)
            } else {
                is_client_expr(&call.receiver, &self.names.clients, self.imports_reqwest_client)
            };
            let result = Receiver::classify(known, self.names.has_type(&call.receiver));
            if router {
                self.unresolved_route |= result == Receiver::Unresolved;
                self.has_dynamic_route |=
                    result.report(&mut self.unresolved, line, || "Rust route receiver".into());
            } else if result.report(&mut self.unresolved, line, || "Rust HTTP client".into()) {
                self.client_lines.push(line);
            }
        }
        visit::visit_expr_method_call(self, call);
    }
}
