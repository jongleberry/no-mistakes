impl Reader<'_> {
    fn mock_default(&self, expr: &Expr) -> bool {
        matches!(
            self.qualified(expr).as_deref(),
            Some("mock.DEFAULT" | "unittest.mock.DEFAULT")
        )
    }

    // patch.multiple supplies named arguments, including keyword-only ones.
    fn keyword_mocks(
        &mut self,
        function: &ruff_python_ast::StmtFunctionDef,
        call: &ruff_python_ast::ExprCall,
    ) {
        for arg in function
            .parameters
            .args
            .iter()
            .chain(&function.parameters.kwonlyargs)
        {
            let offset = arg.parameter.name.range.start().to_u32();
            if !self.patch_params.contains(&offset) {
                continue;
            }
            let name = arg.parameter.name.as_str();
            if call
                .arguments
                .keywords
                .iter()
                .any(|kw| kw.arg.as_deref() == Some(name) && self.mock_default(&kw.value))
            {
                self.file.mock_args.insert(
                    offset,
                    super::MockArgs {
                        index: 0,
                        injected: vec![self.star_guards(&call.func)],
                    },
                );
            }
        }
    }

    // patch decorators without an explicit replacement supply leading mock
    // arguments before pytest assigns fixtures. Methods also receive self.
    fn record_mock_arguments(&mut self, function: &ruff_python_ast::StmtFunctionDef) {
        if self.patch_params.is_empty() {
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
                    "mock.patch.multiple" | "unittest.mock.patch.multiple" => {
                        self.keyword_mocks(function, call);
                        return None;
                    }
                    _ => return None,
                };
                call.arguments
                    .find_argument_value("new", position)
                    .is_none_or(|expr| self.mock_default(expr))
                    .then(|| self.star_guards(&call.func))
            })
            .collect();
        let method = self.scopes.last().is_some_and(|scope| scope.class)
            && !function.decorator_list.iter().any(|d| {
                matches!(&d.expression,
                Expr::Name(name) if name.id.as_str() == "staticmethod")
            });
        for (index, arg) in function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .skip(usize::from(method))
            .take(injected.len())
            .enumerate()
        {
            let offset = arg.parameter.name.range.start().to_u32();
            if self.patch_params.contains(&offset) {
                self.file.mock_args.insert(
                    offset,
                    super::MockArgs {
                        index,
                        injected: injected.clone(),
                    },
                );
            }
        }
    }
}

impl Reader<'_> {
    fn string_dependency(
        &self,
        func: &Expr,
        value: String,
        origin: super::Origin,
    ) -> super::StringTarget {
        super::StringTarget {
            value,
            origin,
            guards: self.star_guards(func),
        }
    }
}
