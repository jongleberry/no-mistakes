impl Reader<'_> {
    fn route(&mut self, expr: &Expr, handler: &str) {
        let Expr::Call(call) = expr else { return };
        let qualified = self.qualified(&call.func);
        let (receiver, method) = match qualified.as_deref().and_then(|api| api.rsplit_once('.')) {
            Some(pair) => pair,
            None => {
                let Expr::Attribute(attr) = call.func.as_ref() else {
                    return;
                };
                ("", attr.attr.as_str())
            }
        };
        if !matches!(
            method,
            "route" | "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
        ) {
            return;
        }
        let Some(Expr::StringLiteral(path)) = call.arguments.find_argument_value("path", 0) else {
            return;
        };
        let path = path.value.to_str();
        if !path.is_empty() && !path.starts_with('/') {
            return;
        }
        let route = crate::codebase::lang_frontends::http_evidence::NativeRouteFact {
            method: if method == "route" {
                "*".into()
            } else {
                method.to_ascii_uppercase()
            },
            path: path.into(),
            handler: handler.into(),
            line: self
                .file
                .newlines
                .partition_point(|end| *end < call.start().to_usize())
                + 1,
            implicit_head: method == "get",
        };
        // A later import cannot change a decorator that has already run.
        if let Expr::Attribute(attr) = call.func.as_ref() {
            if let Expr::Name(name) = attr.value.as_ref() {
                let local = name.id.as_str();
                let start = self.file.bound.get(local).copied().unwrap_or_default();
                if start < self.file.stars.len() && self.lookup_binding(local).1 == 0 {
                    self.file.imported_routes.push((
                        super::Router {
                            receiver: receiver.into(),
                            wildcard: Some((local.into(), self.file.stars[start..].to_vec())),
                        },
                        route,
                    ));
                    return;
                }
            }
        }
        if super::local_router(receiver) {
            self.file.routes.push(route);
        } else if receiver.contains('.') {
            self.file.imported_routes.push((
                super::Router {
                    receiver: receiver.to_owned(),
                    wildcard: None,
                },
                route,
            ));
        }
    }
}
