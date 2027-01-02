type Marked<'s> = (&'s [Expr], String, Vec<super::StarGuard>);
// Resolve decorators and string targets at the call site, before a later
// assignment or import can change the meaning of a local name.
impl Reader<'_> {
    fn qualified(&self, expr: &Expr) -> Option<String> {
        self.patch_qualified(expr)
            .filter(|path| !Self::patch_marker(path))
    }

    fn patch_qualified(&self, expr: &Expr) -> Option<String> {
        let mut parts = Vec::new();
        let mut base = expr;
        while let Expr::Attribute(attr) = base {
            parts.push(attr.attr.as_str());
            base = &attr.value;
        }
        let Expr::Name(name) = base else { return None };
        let (binding, _) = self.patch_binding(name.id.as_str());
        let mut path = binding?.clone();
        for part in parts.into_iter().rev() {
            path.push('.');
            path.push_str(part);
            if let Some(binding) = self.scopes.last()?.modules.get(&path) {
                path = binding.clone()?;
            }
        }
        Some(path)
    }

    fn string_target(&mut self, call: &ruff_python_ast::ExprCall) {
        let Some(api) = self.patch_qualified(&call.func) else {
            self.django_star_call(call);
            return;
        };
        self.django_call(&api, call);
        let module = api == "importlib.import_module";
        let direct_dict = matches!(api.as_str(), "mock.patch.dict" | "unittest.mock.patch.dict");
        let (monkey, origin) = Self::patch_origin(&api, module || direct_dict);
        let Some(origin) = origin else { return };
        let dict = api.ends_with(".dict");
        let mocker = matches!(origin, super::Origin::Mocker(_));
        let object = mocker && (api.ends_with(".object") || api.ends_with(".spy"));
        let key = if api.ends_with(".spy") {
            "obj"
        } else if module {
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
        if monkey && Self::object_overload(call, &api) {
            return;
        }
        if object && self.qualified(arg).is_some() {
            // An imported object already has a dependency from its import.
            return;
        }
        let literal = Self::target_name(arg, module, call).or_else(|| {
            if !(monkey || mocker) || !arg.is_name_expr() {
                return None;
            }
            self.route_string(arg)
        });
        let owner = literal.as_deref().and_then(|target| {
            if module || dict || object || (mocker && api.ends_with(".multiple")) {
                Some(target)
            } else {
                target.rsplit_once('.').map(|(owner, _)| owner)
            }
        });
        if let Some(owner) = owner.filter(|name| Self::valid_module(name)) {
            let direct_monkey = matches!(&origin, super::Origin::Parameter(id)
                if self.file.flow.fixtures.get(id).is_some_and(|(_, name)| name == "monkeypatch"));
            if direct_monkey || matches!(origin, super::Origin::Direct | super::Origin::Monkey) {
                self.file.absolute.insert(owner.to_owned());
            }
            let target = self.string_dependency(&call.func, owner.to_owned(), origin);
            self.file.targets.insert(target);
        } else if literal.is_none() && !(dict && self.mapping_argument(arg)) {
            let line = self
                .file
                .newlines
                .partition_point(|end| *end < arg.start().to_usize())
                + 1;
            let api = if monkey {
                format!("monkeypatch.{}", api.rsplit('.').next().unwrap_or_default())
            } else if let super::Origin::Mocker(id) = &origin {
                format!("mocker{}", &api[id.len()..])
            } else if matches!(origin, super::Origin::Imported(_)) {
                if dict {
                    "unittest.mock.patch.dict".into()
                } else {
                    "unittest.mock.patch".into()
                }
            } else {
                api
            };
            let message = format!("Cannot resolve computed {api} target on line {line}. Use a literal dotted name or run the package tests.");
            let gap = self.string_dependency(&call.func, message, origin);
            self.file.gaps.insert(gap);
        }
    }

    fn bind_marker(&mut self, local: &str, marker: &str, guards: &[super::StarGuard]) {
        self.bind_route_value(local, marker);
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
                if let (Some(binding), 0) = self.patch_binding(local) {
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
        if let Some(marker) = self
            .patch_qualified(value)
            .filter(|m| Self::patch_marker(m))
        {
            return Some((targets, marker, self.star_guards(value)));
        }
        if value.is_dict_expr() {
            return Some((targets, "<mapping>".into(), vec![]));
        }
        let Expr::Call(call) = value else {
            let (identity, guards) = self.assignment_identity(value)?;
            return Some((targets, identity, guards));
        };
        if self.patch_qualified(&call.func).as_deref() == Some("pytest.MonkeyPatch") {
            return Some((targets, "<context>".into(), self.star_guards(&call.func)));
        }
        self.route_receiver_target(call, targets)
    }
}

include!("python_route_decorators.rs");
include!("python_router_factory.rs");
include!("python_fastapi_reader.rs");

include!("python_mock_args.rs");

include!("python_patch_targets.rs");
