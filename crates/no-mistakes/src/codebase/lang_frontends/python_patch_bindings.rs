// Keep patch-only provenance for calls, but never use it as import evidence.
fn provider(binding: Option<&String>) -> Option<&String> {
    binding.filter(|value| !Reader::patch_marker(value))
}

impl Reader<'_> {
    fn receiver_value(&mut self, stmt: &Stmt, attributes: &[String], marked: Option<&Marked<'_>>) {
        let expr = match stmt {
            Stmt::Return(ret) => ret.value.as_deref(),
            Stmt::Expr(e) => match e.value.as_ref() {
                Expr::Yield(y) => y.value.as_deref(),
                _ => None,
            },
            Stmt::Assign(a) if !attributes.is_empty() => Some(a.value.as_ref()),
            Stmt::AnnAssign(a) if !attributes.is_empty() => a.value.as_deref(),
            _ => None,
        };
        let Some(expr) = expr else { return };
        let offset = stmt.start().to_u32();
        let mut inputs = vec![(expr, false)];
        while let Some((input, uncertain)) = inputs.pop() {
            let binding = marked
                .filter(|_| !uncertain)
                .map(|(_, marker, _)| marker.clone())
                .or_else(|| self.patch_qualified(input));
            let value = match input {
                Expr::Call(call)
                    if self.patch_qualified(&call.func).as_deref()
                        == Some("pytest.MonkeyPatch") =>
                {
                    ("<context>".to_owned(), self.star_guards(&call.func))
                }
                Expr::Call(call) => {
                    inputs.extend(call.arguments.args.iter().map(|a| (a, true)));
                    inputs.extend(call.arguments.keywords.iter().map(|k| (&k.value, true)));
                    continue;
                }
                Expr::If(cond) => {
                    inputs.extend([(cond.body.as_ref(), true), (cond.orelse.as_ref(), true)]);
                    continue;
                }
                _ => {
                    let Some(id) = binding.filter(|m| Self::patch_parameter(m) || m == "<context>")
                    else {
                        continue;
                    };
                    (id, self.star_guards(input))
                }
            };
            self.file
                .flow
                .values
                .entry(offset)
                .or_default()
                .push(super::Returned {
                    marker: value.0,
                    guards: value.1,
                    uncertain,
                });
        }
    }

    fn patch_marker(value: &str) -> bool {
        value.starts_with("<parameter:")
            || value.starts_with("<string:")
            || value.starts_with("<helper:")
            || value.starts_with("<context>")
    }

    // Only patch transfers follow nested definitions. Their source position
    // distinguishes same-named helpers in separate lexical scopes.
    fn bind_helper(&mut self, function: &ruff_python_ast::StmtFunctionDef) {
        let id = function.start().to_usize();
        let marker = format!("<helper:{id}>");
        self.file.flow.nested.insert(marker.clone(), id);
        self.bind(function.name.as_str(), Some(marker));
    }

    fn patch_parameters(&mut self, body: &Deferred<'_>, params: &ruff_python_ast::Parameters) {
        let mut markers = Vec::new();
        for param in params {
            let name = param.name().as_str();
            let offset = param.name().start().to_u32();
            let marker = format!("<parameter:{offset}>");
            if self.patch_params.contains(&offset) {
                self.file
                    .flow
                    .fixtures
                    .insert(marker.clone(), (offset, name.to_owned()));
            }
            markers.push((name.to_owned(), marker.clone()));
            self.bind(name, Some(marker));
        }
        if let Deferred::Function(function) = body {
            self.file
                .flow
                .parameters
                .insert(function.start().to_usize(), markers);
        }
    }

    // Record transfers before direct_call can consume a call during replay.
    fn patch_arguments(&mut self, expr: &Expr) {
        let Expr::Call(call) = expr else { return };
        if self.annotation {
            return;
        }
        for (index, arg) in call.arguments.args.iter().enumerate() {
            self.transfer(call, arg, Some(index), None);
        }
        for kw in &call.arguments.keywords {
            if let Some(key) = &kw.arg {
                self.transfer(call, &kw.value, None, Some(key.as_str()));
            }
        }
    }

    fn transfer(
        &mut self,
        call: &ruff_python_ast::ExprCall,
        arg: &Expr,
        position: Option<usize>,
        keyword: Option<&str>,
    ) {
        let Expr::Name(name) = arg else { return };
        let Some(marker) = self.patch_binding(name.id.as_str()).0 else {
            return;
        };
        let origin = match marker.as_str() {
            "<context>" => super::Origin::Direct,
            id if Self::patch_parameter(id) => super::Origin::Parameter(id.into()),
            _ => return,
        };
        let callee = match self.patch_qualified(&call.func) {
            Some(api) if self.file.flow.nested.contains_key(&api) => api,
            Some(api) if !api.starts_with('<') => api,
            None => {
                let Expr::Name(name) = &*call.func else {
                    return;
                };
                if self.lookup_binding(name.id.as_str()).1 != 0 {
                    return;
                }
                name.id.to_string()
            }
            _ => return,
        };
        let argument = self.string_dependency(arg, String::new(), origin);
        self.file.flow.transfers.push(super::Transfer {
            argument,
            callee,
            callee_guards: self.star_guards(&call.func),
            position,
            keyword: keyword.map(str::to_owned),
        });
    }

    fn context_binding<'a>(
        &self,
        item: &'a ruff_python_ast::WithItem,
    ) -> Option<(&'a str, String, Vec<super::StarGuard>)> {
        let Expr::Call(call) = &item.context_expr else {
            return None;
        };
        let Some(Expr::Name(name)) = item.optional_vars.as_deref() else {
            return None;
        };
        let api = self.patch_qualified(&call.func)?;
        // A scoped receiver has the same fixture or parameter provenance as
        // its parent. Only the pytest class establishes a new direct origin.
        let marker = match api.strip_suffix(".context") {
            Some("pytest.MonkeyPatch" | "<context>") => "<context>",
            Some(receiver) if Self::patch_parameter(receiver) => receiver,
            _ => return None,
        };
        Some((
            name.id.as_str(),
            marker.to_owned(),
            self.star_guards(&call.func),
        ))
    }
}
