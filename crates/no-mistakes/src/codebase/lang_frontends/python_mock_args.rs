impl Reader<'_> {
    fn fixture_position(&self, body: &Deferred<'_>) -> Option<u32> {
        let Deferred::Function(f) = body else {
            return None;
        };
        let id = f.name.range.start().to_u32();
        self.monkeypatch.contains(&id).then_some(id)
    }

    // patch decorators without an explicit replacement supply leading mock
    // arguments before pytest assigns fixtures. Methods also receive self.
    fn record_mock_arguments(&mut self, function: &ruff_python_ast::StmtFunctionDef) {
        if !self
            .monkeypatch
            .contains(&function.name.range.start().to_u32())
        {
            return;
        }
        let injected: Vec<_> = function
            .decorator_list
            .iter()
            .filter_map(|decorator| {
                let Expr::Call(call) = &decorator.expression else {
                    return None;
                };
                let path = self.qualified(&call.func)?;
                let position = match path.as_str() {
                    "mock.patch" | "unittest.mock.patch" => 1,
                    "mock.patch.object" | "unittest.mock.patch.object" => 2,
                    _ => return None,
                };
                call.arguments
                    .find_argument_value("new", position)
                    .is_none()
                    .then(|| self.star_guards(&call.func))
            })
            .collect();
        let method = self.scopes.last().is_some_and(|scope| scope.class)
            && !function.decorator_list.iter().any(|d| {
                matches!(&d.expression,
                Expr::Name(name) if name.id.as_str() == "staticmethod")
            });
        let position = function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .skip(usize::from(method))
            .position(|arg| arg.parameter.name.as_str() == "monkeypatch");
        if let Some(index) = position.filter(|index| *index < injected.len()) {
            self.file.mock_args.insert(
                function.name.range.start().to_u32(),
                super::MockArgs { index, injected },
            );
        }
    }
}

impl Reader<'_> {
    fn string_dependency(
        &self,
        func: &Expr,
        monkey: bool,
        value: String,
        origin: super::Origin,
    ) -> super::StringTarget {
        super::StringTarget {
            value,
            origin,
            fixture: if monkey {
                self.scopes.iter().rev().find_map(|scope| scope.fixture)
            } else {
                None
            },
            guards: self.star_guards(func),
        }
    }
}
