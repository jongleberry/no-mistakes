// Only use immutable routes! bindings in a direct builder chain in the
// declaring block. Nested closures and blocks may shadow the binding.
impl MountVisitor {
    fn collect_route_lists(&mut self, block: &syn::Block) {
        let mut lists = HashMap::new();
        for stmt in &block.stmts {
            let expr = match stmt {
                syn::Stmt::Local(local) => local.init.as_ref().map(|init| init.expr.as_ref()),
                syn::Stmt::Expr(expr, _) => Some(expr),
                _ => None,
            };
            let mut receiver = expr;
            while let Some(Expr::MethodCall(call)) = receiver {
                if call.method == "mount" {
                    if let Some(Expr::Path(path)) = call.args.get(1) {
                        if let Some(handlers) = path
                            .path
                            .get_ident()
                            .and_then(|id| lists.get(&id.to_string()))
                        {
                            let pos = call.method.span().start();
                            self.route_lists
                                .insert((pos.line, pos.column), Vec::clone(handlers));
                        }
                    }
                }
                receiver = Some(&call.receiver);
            }
            if let syn::Stmt::Local(local) = stmt {
                let syn::Pat::Ident(binding) = &local.pat else {
                    lists.clear();
                    continue;
                };
                let name = binding.ident.to_string();
                lists.remove(&name);
                if binding.mutability.is_none() && binding.by_ref.is_none() {
                    if let Some(Expr::Macro(mac)) = expr {
                        if let Some(handlers) = route_macro_segments(mac) {
                            lists.insert(name, handlers);
                        }
                    }
                }
            }
        }
    }
}
