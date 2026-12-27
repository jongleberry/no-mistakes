impl Reader<'_> {
    fn route(&mut self, expr: &Expr, handler: &str) {
        let Expr::Call(call) = expr else { return };
        let Some(api) = self.qualified(&call.func) else {
            return;
        };
        let Some((receiver, method)) = api.rsplit_once('.') else {
            return;
        };
        let local = matches!(
            receiver,
            "<router>" | "flask.current_app" | "flask" | "fastapi"
        );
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
        if local {
            self.file.routes.push(route);
        } else if receiver.contains('.') {
            self.file.imported_routes.push((receiver.to_owned(), route));
        }
    }
}
