type Marked<'s> = (&'s [Expr], String, Vec<super::StarGuard>);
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
        let Some(target) = Self::target_name(arg, module, call) else {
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
        let target = target.as_str();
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

    fn target_name(arg: &Expr, module: bool, call: &ruff_python_ast::ExprCall) -> Option<String> {
        let Expr::StringLiteral(literal) = arg else {
            return None;
        };
        let name = literal.value.to_str();
        if !module || !name.starts_with('.') {
            return Some(name.to_owned());
        }
        let Expr::StringLiteral(package) = call.arguments.find_argument_value("package", 1)? else {
            return None;
        };
        let mut base = package.value.to_str();
        let suffix = name.trim_start_matches('.');
        for _ in 1..(name.len() - suffix.len()) {
            base = base.rsplit_once('.')?.0;
        }
        Some(if suffix.is_empty() {
            base.to_owned()
        } else {
            format!("{base}.{suffix}")
        })
    }

    fn bind_marker(&mut self, local: &str, marker: &str, guards: &[super::StarGuard]) {
        self.bind(local, Some(marker.to_owned()));
        if !guards.is_empty() {
            self.scopes
                .last_mut()
                .expect("module scope")
                .guards
                .insert(local.to_owned(), guards.to_vec());
        }
    }

    fn star_guards(&self, mut base: &Expr) -> Vec<super::StarGuard> {
        while let Expr::Attribute(attr) = base {
            base = &attr.value;
        }
        let mut guards = Vec::new();
        if let Expr::Name(name) = base {
            let local = name.id.as_str();
            let (_, mut owner) = self.lookup_binding(local);
            if owner == 0 {
                owner = self
                    .scopes
                    .iter()
                    .rposition(|scope| scope.global_writes.contains_key(local))
                    .unwrap_or(0);
            }
            if let Some(inherited) = self.scopes[owner].guards.get(local) {
                guards.clone_from(inherited);
            }
            let start = self.file.bound.get(local).copied().unwrap_or_default();
            let end = self.file.stars.len();
            if start < end {
                if let (Some(binding), 0) = self.lookup_binding(local) {
                    if guards.is_empty() {
                        guards.push(Vec::new());
                    }
                    for path in &mut guards {
                        path.push((
                            local.to_owned(),
                            binding.clone(),
                            self.file.stars[start..].to_vec(),
                        ));
                    }
                }
            }
        }
        guards
    }

    fn marked_targets<'s>(&mut self, stmt: &'s Stmt) -> Option<Marked<'s>> {
        let (value, targets) = match stmt {
            Stmt::Assign(assign) => (assign.value.as_ref(), assign.targets.as_slice()),
            Stmt::AnnAssign(assign) => (
                assign.value.as_deref()?,
                std::slice::from_ref(assign.target.as_ref()),
            ),
            _ => return None,
        };
        if matches!(value, Expr::StringLiteral(_) | Expr::BinOp(_)) {
            if let Some(path) = self.route_string(value) {
                let marker = format!("<string:{}>", self.route_strings.len());
                self.route_strings.insert(marker.clone(), path);
                return Some((targets, marker, vec![]));
            }
        }
        if value.is_dict_expr() {
            return Some((targets, "<mapping>".into(), vec![]));
        }
        let Expr::Call(call) = value else {
            let (identity, guards) = self.assignment_identity(value)?;
            return Some((targets, identity, guards));
        };
        (self.router_constructor(call) || self.router_factory(call))
            .then(|| (targets, "<router>".into(), vec![]))
    }
}

include!("python_route_decorators.rs");

include!("python_router_factory.rs");

include!("python_mock_args.rs");
