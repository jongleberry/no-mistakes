impl Reader<'_> {
    // patch decorators without an explicit replacement supply leading mock
    // arguments before pytest assigns fixtures. Methods also receive self.
    fn mock_injects_monkeypatch(&self, function: &ruff_python_ast::StmtFunctionDef) -> bool {
        if !self
            .monkeypatch
            .contains(&function.name.range.start().to_u32())
        {
            return false;
        }
        let injected = function
            .decorator_list
            .iter()
            .filter(|decorator| {
                let Expr::Call(call) = &decorator.expression else {
                    return false;
                };
                let Some(path) = self.qualified(&call.func) else {
                    return false;
                };
                let position = match path.as_str() {
                    "mock.patch" | "unittest.mock.patch" => 1,
                    "mock.patch.object" | "unittest.mock.patch.object" => 2,
                    _ => return false,
                };
                call.arguments
                    .find_argument_value("new", position)
                    .is_none()
            })
            .count();
        let method = self.scopes.last().is_some_and(|scope| scope.class)
            && !function.decorator_list.iter().any(|d| {
                matches!(&d.expression,
                Expr::Name(name) if name.id.as_str() == "staticmethod")
            });
        function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .skip(usize::from(method))
            .take(injected)
            .any(|arg| arg.parameter.name.as_str() == "monkeypatch")
    }
}
