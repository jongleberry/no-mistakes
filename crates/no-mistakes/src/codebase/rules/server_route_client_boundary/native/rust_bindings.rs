use super::{is_client_expr, is_client_type, is_router_expr, is_router_type, Expr, Names, Pat, RustBoundaryVisitor};
impl RustBoundaryVisitor {
    pub(super) fn bind(&mut self, pat: &Pat, ty: Option<&syn::Type>, init: Option<&Expr>) {
        let (pat, ty) = match pat {
            Pat::Type(p) => (p.pat.as_ref(), Some(p.ty.as_ref())),
            _ => (pat, ty),
        };
        let Pat::Ident(ident) = pat else { return };
        let name = ident.ident.to_string();
        let client = ty.map_or_else(
            || init.is_some_and(|e| is_client_expr(e, &self.names.clients, self.imports_reqwest_client)),
            |t| is_client_type(t, self.imports_reqwest_client),
        );
        let router = ty.map_or_else(
            || init.is_some_and(|e| is_router_expr(e, &self.names.routers, self.imports_server_router)),
            |t| is_router_type(t, self.imports_server_router),
        );
        let declared =
            ty.is_some_and(|t| !matches!(t, syn::Type::Infer(_))) || init.is_some_and(|e| self.names.has_type(e));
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
}

impl Names {
    pub(super) fn has_type(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Path(p) => p
                .path
                .get_ident()
                .is_some_and(|id| self.declared.contains(&id.to_string())),
            Expr::Reference(r) => self.has_type(&r.expr),
            Expr::Paren(p) => self.has_type(&p.expr),
            Expr::Struct(_) => true,
            _ => false,
        }
    }
}
