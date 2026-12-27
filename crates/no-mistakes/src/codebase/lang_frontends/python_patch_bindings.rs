impl Reader<'_> {
    fn patch_marker(value: &str) -> bool {
        value.starts_with("<parameter:")
            || value.starts_with("<literal>:")
            || value.starts_with("<context>")
    }

    fn patch_parameters(
        &mut self,
        body: &Deferred<'_>,
        fixture: Option<u32>,
        params: &ruff_python_ast::Parameters,
    ) {
        let mut markers = Vec::new();
        for param in params {
            let name = param.name().as_str();
            let marker = if fixture.is_some() && name == "monkeypatch" {
                "<monkeypatch>".to_owned()
            } else {
                format!("<parameter:{}>", param.name().start().to_u32())
            };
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
            "<monkeypatch>" | "<context>" => super::Origin::Direct,
            id if id.starts_with("<parameter:") && id.ends_with('>') => {
                super::Origin::Parameter(id.into())
            }
            _ => return,
        };
        let callee = match self.qualified(&call.func) {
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
        let argument =
            self.string_dependency(arg, marker == "<monkeypatch>", String::new(), origin);
        self.file.flow.transfers.push(super::Transfer {
            argument,
            callee,
            position,
            keyword: keyword.map(str::to_owned),
        });
    }

    fn context_binding(&mut self, item: &ruff_python_ast::WithItem) {
        let Expr::Call(call) = &item.context_expr else {
            return;
        };
        let Some(Expr::Name(name)) = item.optional_vars.as_deref() else {
            return;
        };
        if self.qualified(&call.func).as_deref() == Some("pytest.MonkeyPatch.context") {
            self.bind_marker(name.id.as_str(), "<context>", &self.star_guards(&call.func));
        }
    }
}
