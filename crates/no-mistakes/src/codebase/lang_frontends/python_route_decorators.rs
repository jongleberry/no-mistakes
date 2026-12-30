impl Reader<'_> {
    // Use the binding at evaluation time. Reassignment, joins and shadowing
    // invalidate the marker just as they do for a router.
    fn route_string(&self, value: &Expr) -> Option<String> {
        match value {
            Expr::StringLiteral(s) => Some(s.value.to_str().to_owned()),
            Expr::Name(_) if self.star_guards(value).is_empty() => self
                .route_strings
                .get(&self.patch_qualified(value)?)
                .cloned(),
            Expr::BinOp(sum) if sum.op == ruff_python_ast::Operator::Add => {
                let mut left = self.route_string(&sum.left)?;
                let right = self.route_string(&sum.right)?;
                // Repeated doubling must not expand a small file without bound.
                if left.len() + right.len() > 8192 {
                    return None;
                }
                left.push_str(&right);
                Some(left)
            }
            _ => None,
        }
    }

    fn route(&mut self, expr: &Expr, handler: &str) {
        let Expr::Call(call) = expr else { return };
        let qualified = self.qualified(&call.func);
        let (receiver, method) = match qualified.as_deref().and_then(|api| api.rsplit_once('.')) {
            Some(pair) => pair,
            None => {
                let Expr::Attribute(attr) = call.func.as_ref() else {
                    return;
                };
                let receiver = if self.factory_result(&attr.value) {
                    super::FACTORY
                } else {
                    ""
                };
                (receiver, attr.attr.as_str())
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
        let line = self
            .file
            .newlines
            .partition_point(|end| *end < call.start().to_usize())
            + 1;
        let argument = call
            .arguments
            .find_argument_value("path", 0)
            .or_else(|| call.arguments.find_keyword("rule").map(|kw| &kw.value));
        let mut paths = match call.func.as_ref() {
            Expr::Attribute(attr) if attr.value.is_name_expr() => self
                .assignment_identity(&attr.value)
                .map(|(_, guards)| guards)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let unguarded = paths.is_empty();
        if unguarded {
            paths.push(Vec::new());
        }
        let Some(path) = argument.and_then(|value| self.route_string(value)) else {
            for guards in paths {
                self.file.unreadable_paths.push((
                    super::Router {
                        warn_unverified: false,
                        receiver: receiver.into(),
                        guards,
                    },
                    line,
                    handler.into(),
                ));
            }
            return;
        };
        if !path.is_empty() && !path.starts_with('/') {
            return;
        }
        let route = crate::codebase::lang_frontends::http_evidence::NativeRouteFact {
            method: if method == "route" {
                "*".into()
            } else {
                method.to_ascii_uppercase()
            },
            path,
            handler: handler.into(),
            line,
            implicit_head: method == "get",
        };
        if unguarded && super::local_router(receiver) {
            if let Expr::Attribute(attr) = call.func.as_ref() {
                if let Expr::Name(name) = attr.value.as_ref() {
                    if self.file.fastapi.routers.contains_key(name.id.as_str()) {
                        self.file
                            .fastapi
                            .local_routes
                            .push((name.id.to_string(), route.clone()));
                    }
                }
            }
            self.file.routes.push(route);
            return;
        }
        for guards in paths {
            self.file.imported_routes.push((
                super::Router {
                    warn_unverified: matches!(argument, Some(Expr::StringLiteral(_))),
                    receiver: receiver.into(),
                    guards,
                },
                route.clone(),
            ));
        }
    }

    fn assignment_identity(&self, value: &Expr) -> Option<(String, Vec<super::StarGuard>)> {
        if self.factory_result(value) {
            return Some((super::FACTORY.into(), self.star_guards(value)));
        }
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
