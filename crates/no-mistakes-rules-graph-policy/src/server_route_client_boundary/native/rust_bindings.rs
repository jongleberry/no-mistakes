use super::{helpers::scan_use_tree, HashMap, Receiver};
use super::{
    is_client_expr, is_client_type, is_router_expr, is_router_type, Expr, Names, Pat,
    RustBoundaryVisitor,
};
use syn::{ExprMethodCall, Type};

impl RustBoundaryVisitor<'_> {
    pub(super) fn bind(&mut self, pat: &Pat, ty: Option<&Type>, init: Option<&Expr>) {
        let (pat, ty) = match pat {
            Pat::Type(p) => (p.pat.as_ref(), Some(p.ty.as_ref())),
            _ => (pat, ty),
        };
        if let Pat::TupleStruct(extractor) = pat {
            for elem in &extractor.elems {
                self.bind(elem, ty, None);
            }
            return;
        }
        let Pat::Ident(ident) = pat else { return };
        let ty = ty.map(unwrap_wrapper_type);
        let name = ident.ident.to_string();
        let client = ty.is_some_and(|t| is_client_type(t, self.imports_reqwest_client))
            || init.is_some_and(|e| self.receiver(e, false) == Receiver::Known);
        let router = ty.is_some_and(|t| is_router_type(t, self.imports_server_router))
            || init.is_some_and(|e| self.receiver(e, true) == Receiver::Known);
        let declared = ty.is_some_and(|t| !matches!(t, Type::Infer(_)))
            || init.is_some_and(|e| self.names.has_type(e));
        self.names.types.remove(&name);
        if let Some(owner) = ty.and_then(type_name) {
            self.names.types.insert(name.clone(), owner);
        }
        for (set, keep) in [
            (&mut self.names.clients, client),
            (&mut self.names.routers, router),
            (&mut self.names.declared, declared),
        ] {
            set.remove(&name);
            if keep {
                set.insert(name.clone());
            }
        }
    }

    pub(super) fn receiver(&self, expr: &Expr, router: bool) -> Receiver {
        if let Expr::Field(f) = expr {
            if let (Expr::Path(base), syn::Member::Named(field)) = (&*f.base, &f.member) {
                let id = base.path.get_ident().map(ToString::to_string);
                let owner = match id.as_deref() {
                    Some("self") => self.owner.as_ref(),
                    Some(name) => self.names.types.get(name),
                    None => None,
                };
                if let Some(ty) = owner.and_then(|o| self.fields.get(o)?.get(&field.to_string())) {
                    let ty = unwrap_wrapper_type(ty);
                    let known = if router {
                        is_router_type(ty, self.imports_server_router)
                    } else {
                        is_client_type(ty, self.imports_reqwest_client)
                    };
                    return Receiver::classify(known, true);
                }
            }
        }
        let known = if router {
            is_router_expr(expr, &self.names.routers, self.imports_server_router)
        } else {
            is_client_expr(expr, &self.names.clients, self.imports_reqwest_client)
        };
        Receiver::classify(known, self.names.has_type(expr))
    }

    // Follow only the receiver spine. Calls in headers, bodies or other
    // arguments do not become requests just because the outer call sends one.
    pub(super) fn check_send(&mut self, mut expr: &Expr) {
        while let Expr::MethodCall(call) = expr {
            if request_method(call) {
                if self.receiver(&call.receiver, false) == Receiver::Unresolved {
                    self.pending.push(call.method.span().start().line);
                }
                break;
            }
            expr = &call.receiver;
        }
    }
}

pub(super) fn request_method(call: &ExprMethodCall) -> bool {
    matches!(
        call.method.to_string().as_str(),
        "get" | "post" | "put" | "patch" | "delete" | "head" | "request"
    )
}

pub(super) fn unwrap_wrapper_type(mut ty: &Type) -> &Type {
    loop {
        match ty {
            Type::Reference(r) => ty = &r.elem,
            Type::Path(p) => {
                let Some(seg) = p.path.segments.last() else {
                    return ty;
                };
                if !matches!(
                    seg.ident.to_string().as_str(),
                    "State" | "Extension" | "Data" | "Arc"
                ) {
                    return ty;
                }
                let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
                    return ty;
                };
                let Some(syn::GenericArgument::Type(inner)) = args
                    .args
                    .iter()
                    .find(|a| matches!(a, syn::GenericArgument::Type(_)))
                else {
                    return ty;
                };
                ty = inner;
            }
            _ => return ty,
        }
    }
}

pub(super) fn type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(p) => Some(p.path.segments.last()?.ident.to_string()),
        Type::Reference(r) => type_name(&r.elem),
        _ => None,
    }
}

impl Names {
    fn has_type(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Path(p) => p
                .path
                .get_ident()
                .is_some_and(|id| self.declared.contains(&id.to_string())),
            Expr::Reference(r) => self.has_type(&r.expr),
            Expr::Paren(p) => self.has_type(&p.expr),
            Expr::Struct(_) => true,
            Expr::Call(c) => {
                matches!(&*c.func, Expr::Path(p) if p.path.segments.last().is_some_and(|s|
                matches!(s.ident.to_string().as_str(), "new" | "default" | "get" | "post" | "put" | "patch" | "delete" | "resource" | "scope")))
            }
            Expr::MethodCall(c) if request_method(c) => self.has_type(&c.receiver),
            _ => false,
        }
    }
}
impl<'a> RustBoundaryVisitor<'a> {
    pub(super) fn new(file: &'a syn::File) -> Self {
        let mut imports_reqwest_client = false;
        let mut imports_server_router = false;
        let mut client_evidence = false;
        for item in &file.items {
            if let syn::Item::Use(item_use) = item {
                scan_use_tree(
                    &item_use.tree,
                    &mut Vec::new(),
                    &mut imports_reqwest_client,
                    &mut imports_server_router,
                    &mut client_evidence,
                );
            }
        }
        Self {
            imports_reqwest_client,
            imports_server_router,
            owner: None,
            fields: fields(file),
            pending: Vec::new(),
            client_evidence: imports_reqwest_client || client_evidence,
            names: Names::default(),
            unresolved_route: false,
            unresolved: Vec::new(),
            has_dynamic_route: false,
            client_lines: Vec::new(),
        }
    }
}

fn fields(file: &syn::File) -> HashMap<String, HashMap<String, &Type>> {
    let mut types = HashMap::new();
    for item in &file.items {
        if let syn::Item::Struct(owner) = item {
            let fields = owner
                .fields
                .iter()
                .filter_map(|f| Some((f.ident.as_ref()?.to_string(), &f.ty)))
                .collect();
            types.insert(owner.ident.to_string(), fields);
        }
    }
    types
}
