// Resolve decorators and string targets at the call site, before a later
// assignment or import can change the meaning of a local name.
impl Reader<'_> {
    fn qualified(&self, expr: &Expr) -> Option<String> {
        let mut parts = Vec::new();
        let mut base = expr;
        while let Expr::Attribute(attr) = base {
            parts.push(attr.attr.as_str());
            base = &attr.value;
        }
        let Expr::Name(name) = base else { return None };
        let (binding, _) = self.lookup_binding(name.id.as_str());
        let mut path = binding?.clone();
        for part in parts.into_iter().rev() {
            path.push('.');
            path.push_str(part);
        }
        Some(path)
    }

    fn string_target(&mut self, call: &ruff_python_ast::ExprCall) {
        let Some(api) = self.qualified(&call.func) else {
            return;
        };
        let monkey = matches!(
            api.as_str(),
            "<monkeypatch>.setattr" | "<monkeypatch>.delattr"
        );
        let module = api == "importlib.import_module";
        let dict = matches!(api.as_str(), "mock.patch.dict" | "unittest.mock.patch.dict");
        if !monkey
            && !module
            && !dict
            && !matches!(api.as_str(), "mock.patch" | "unittest.mock.patch")
        {
            return;
        }
        let key = if module {
            "name"
        } else if dict {
            "in_dict"
        } else {
            "target"
        };
        let Some(arg) = call.arguments.find_argument_value(key, 0) else {
            return;
        };
        // setattr(obj, name, value) and delattr(obj, name) take an object.
        if monkey
            && (call.arguments.args.len() > if api.ends_with(".setattr") { 2 } else { 1 }
                || call.arguments.find_keyword("name").is_some())
            && !arg.is_string_literal_expr()
        {
            return;
        }
        let Expr::StringLiteral(literal) = arg else {
            if dict
                && (arg.is_dict_expr()
                    || matches!(
                        self.qualified(arg).as_deref(),
                        Some("os.environ" | "os.environb" | "<mapping>")
                    ))
            {
                return;
            }
            let line = self
                .file
                .newlines
                .partition_point(|end| *end < arg.start().to_usize())
                + 1;
            let api = api.replace("<monkeypatch>", "monkeypatch");
            let message = format!("Cannot resolve computed {api} target on line {line}. Use a literal dotted name or run the package tests.");
            let gap = self.string_dependency(&call.func, monkey, message);
            self.file.gaps.insert(gap);
            return;
        };
        let target = literal.value.to_str();
        let target = if module || dict {
            target
        } else if let Some((owner, _)) = target.rsplit_once('.') {
            owner
        } else {
            return;
        };
        if target.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|ch| ch == '_' || ch.is_alphanumeric())
        }) {
            self.file.absolute.insert(target.to_owned());
            let target = self.string_dependency(&call.func, monkey, target.to_owned());
            self.file.targets.insert(target);
        }
    }

    fn string_dependency(&self, func: &Expr, monkey: bool, value: String) -> super::StringTarget {
        let mut base = func;
        while let Expr::Attribute(attr) = base {
            base = &attr.value;
        }
        let mut target = super::StringTarget {
            value,
            monkey,
            guard: None,
        };
        if let Expr::Name(name) = base {
            let local = name.id.as_str();
            let start = self.file.bound.get(local).copied().unwrap_or_default();
            let end = self.file.stars.len();
            if start < end {
                if let (Some(binding), 0) = self.lookup_binding(local) {
                    target.guard = Some((
                        local.to_owned(),
                        binding.clone(),
                        self.file.stars[start..].to_vec(),
                    ));
                }
            }
        }
        target
    }

    fn marked_targets<'s>(&self, stmt: &'s Stmt) -> Option<(&'s [Expr], &'static str)> {
        let (value, targets) = match stmt {
            Stmt::Assign(assign) => (assign.value.as_ref(), assign.targets.as_slice()),
            Stmt::AnnAssign(assign) => (
                assign.value.as_deref()?,
                std::slice::from_ref(assign.target.as_ref()),
            ),
            _ => return None,
        };
        if value.is_dict_expr() {
            return Some((targets, "<mapping>"));
        }
        self.router(value).then_some((targets, "<router>"))
    }

    fn router(&self, value: &Expr) -> bool {
        let Expr::Call(call) = value else {
            return self.qualified(value).as_deref() == Some("<router>");
        };
        matches!(
            self.qualified(&call.func).as_deref(),
            Some(
                "fastapi.FastAPI"
                    | "fastapi.APIRouter"
                    | "fastapi.routing.APIRouter"
                    | "flask.Flask"
                    | "flask.Blueprint"
                    | "starlette.applications.Starlette"
                    | "starlette.routing.Router"
            )
        )
    }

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
