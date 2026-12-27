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
        if matches!(receiver, "unittest.mock" | "mock") {
            return;
        }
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
        if let Expr::Attribute(attr) = call.func.as_ref() {
            if attr.value.is_name_expr() {
                if let Some((_, paths)) = self.assignment_identity(&attr.value) {
                    if !paths.is_empty() {
                        for guards in paths {
                            self.file.imported_routes.push((
                                super::Router {
                                    receiver: receiver.into(),
                                    guards,
                                },
                                route.clone(),
                            ));
                        }
                        return;
                    }
                }
            }
        }
        if super::local_router(receiver) {
            self.file.routes.push(route);
        } else {
            self.file.imported_routes.push((
                super::Router {
                    receiver: receiver.to_owned(),
                    guards: Vec::new(),
                },
                route,
            ));
        }
    }

    fn assignment_identity(&self, value: &Expr) -> Option<(String, Vec<super::StarGuard>)> {
        if let Some(identity) = self.qualified(value) {
            return Some((identity, self.star_guards(value)));
        }
        // A wildcard may supply a name with no lexical binding. Preserve
        // the provider list at the assignment, even if more imports follow.
        let Expr::Name(name) = value else { return None };
        let local = name.id.as_str();
        let start = self.file.bound.get(local).copied().unwrap_or_default();
        if start >= self.file.stars.len() || self.lookup_binding(local).1 != 0 {
            return None;
        }
        let guard = (
            local.into(),
            String::new(),
            self.file.stars[start..].to_vec(),
        );
        Some(("<wildcard>".into(), vec![vec![guard]]))
    }
}
