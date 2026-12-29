impl Reader<'_> {
    fn function(&mut self, function: &StmtFunctionDef) {
        for decorator in &function.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        if let Some(type_params) = &function.type_params {
            self.visit_type_params(type_params);
        }
        for parameter in function.parameters.iter_non_variadic_params() {
            if let Some(default) = parameter.default() {
                self.visit_expr(default);
            }
            if let Some(annotation) = parameter.annotation() {
                self.visit_expr(annotation);
            }
        }
        for parameter in [&function.parameters.vararg, &function.parameters.kwarg]
            .into_iter()
            .flatten()
        {
            if let Some(annotation) = parameter.annotation() {
                self.visit_expr(annotation);
            }
        }
        if let Some(returns) = &function.returns {
            self.visit_expr(returns);
        }
        let outer_prepare = self.prepare;
        if outer_prepare {
            self.bind(function.name.as_str(), None, function.start().to_u32());
        }
        let direct_method = self.scopes.last().is_some_and(|scope| scope.class);
        let descriptor_method = function.decorator_list.iter().any(|decorator| {
            dotted(&decorator.expression)
                .is_some_and(|name| name == "staticmethod" || name == "classmethod")
        });
        let instance_method = direct_method && !descriptor_method;
        let implicit_class = self.classes.last().cloned();
        let positional: Vec<_> = function
            .parameters
            .posonlyargs
            .iter()
            .chain(&function.parameters.args)
            .collect();
        let positional_owners: Vec<_> = positional
            .iter()
            .map(|parameter| {
                parameter
                    .annotation()
                    .and_then(|annotation| self.annotation_type(annotation))
            })
            .collect();
        let declarations = DeclarationScan::read(&function.body);
        self.scopes.push(Scope {
            function: true,
            global_names: declarations.globals,
            nonlocal_names: declarations.nonlocals,
            ..Scope::default()
        });
        self.definition_path
            .push(format!("{}.<locals>", function.name));
        for (index, parameter) in positional.iter().enumerate() {
            let parameter = &parameter.parameter;
            let mut owner = positional_owners.get(index).cloned().flatten();
            if instance_method
                && index == 0
                && parameter.name.as_str() == "self"
                && parameter.annotation.is_none()
            {
                owner = implicit_class.clone().map(PythonTypeRef::Local);
            }
            self.bind(
                parameter.name.as_str(),
                owner,
                parameter.name.start().to_u32(),
            );
        }
        for parameter in &function.parameters.kwonlyargs {
            let owner = parameter
                .annotation()
                .and_then(|annotation| self.annotation_type(annotation));
            self.bind(
                parameter.parameter.name.as_str(),
                owner,
                parameter.parameter.name.start().to_u32(),
            );
        }
        for parameter in [&function.parameters.vararg, &function.parameters.kwarg]
            .into_iter()
            .flatten()
        {
            self.bind(
                parameter.name.as_str(),
                None,
                parameter.name.start().to_u32(),
            );
        }
        if outer_prepare {
            for stmt in &function.body {
                self.visit_stmt(stmt);
            }
        } else {
            self.prepare = true;
            for stmt in &function.body {
                self.visit_stmt(stmt);
            }
            self.prepare = false;
            for stmt in &function.body {
                self.visit_stmt(stmt);
            }
        }
        self.definition_path.pop();
        self.scopes.pop();
        if !outer_prepare {
            self.bind(function.name.as_str(), None, function.start().to_u32());
        }
    }
}
