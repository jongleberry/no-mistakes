impl Reader<'_> {
    fn class(&mut self, class: &StmtClassDef) {
        for decorator in &class.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        if let Some(arguments) = &class.arguments {
            for arg in &arguments.args {
                self.visit_expr(arg);
            }
            for keyword in &arguments.keywords {
                self.visit_expr(&keyword.value);
            }
        }
        let mut path = self.definition_path.clone();
        path.push(class.name.to_string());
        let name = path.join(".");
        if self.prepare {
            self.bind_class(class.name.as_str(), name, class.start().to_u32());
            return;
        }
        let mut info = PythonClass {
            name: name.clone(),
            ..PythonClass::default()
        };
        if let Some(arguments) = &class.arguments {
            for base in &arguments.args {
                if let Some(base) = base_type(base).and_then(|base| self.type_string_in_scope(&base, true)) {
                    info.bases.push(base);
                } else {
                    info.unknown_bases = true;
                }
            }
        }
        collect_class_members(&mut info, &class.body, false);
        self.symbols.classes.push(info);
        self.classes.push(name.clone());
        self.definition_path.push(class.name.to_string());
        self.scopes.push(Scope {
            class: true,
            ..Scope::default()
        });
        self.prepare = true;
        for stmt in &class.body {
            self.visit_stmt(stmt);
        }
        self.prepare = false;
        for stmt in &class.body {
            self.visit_stmt(stmt);
        }
        self.scopes.pop();
        self.classes.pop();
        self.definition_path.pop();
        self.bind_class(class.name.as_str(), name, class.start().to_u32());
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        for decorator in &function.decorator_list {
            self.visit_expr(&decorator.expression);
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
        if self.prepare {
            self.bind(function.name.as_str(), None, function.start().to_u32());
            return;
        }
        let direct_method = self.scopes.last().is_some_and(|scope| scope.class);
        let descriptor_method = function.decorator_list.iter().any(|decorator| {
            dotted(&decorator.expression)
                .is_some_and(|name| name == "staticmethod" || name == "classmethod")
        });
        let instance_method = direct_method && !descriptor_method;
        let implicit_class = self.classes.last().cloned();
        let parameter_owners: Vec<_> = function
            .parameters
            .iter()
            .map(|parameter| {
                parameter
                    .annotation()
                    .and_then(|annotation| self.annotation_type(annotation))
            })
            .collect();
        self.scopes.push(Scope::default());
        for name in self.nonlocal_names.clone() {
            self.bind(&name, None, 0);
        }
        self.definition_path
            .push(format!("{}.<locals>", function.name));
        for (index, parameter) in function.parameters.iter().enumerate() {
            let mut owner = parameter_owners.get(index).cloned().flatten();
            if instance_method
                && index == 0
                && parameter.name().as_str() == "self"
                && parameter.annotation().is_none()
            {
                owner = implicit_class.clone().map(PythonTypeRef::Local);
            }
            self.bind(
                parameter.name().as_str(),
                owner,
                parameter.name().start().to_u32(),
            );
        }
        self.prepare = true;
        for stmt in &function.body {
            self.visit_stmt(stmt);
        }
        self.prepare = false;
        for stmt in &function.body {
            self.visit_stmt(stmt);
        }
        self.definition_path.pop();
        self.scopes.pop();
        self.bind(function.name.as_str(), None, function.start().to_u32());
    }
}

fn base_type(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Subscript(subscript) => base_type(&subscript.value),
        _ => dotted(expr),
    }
}

fn type_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(literal) => {
            let mut parts = literal.value.iter();
            let value = parts.next()?.as_str();
            if parts.next().is_none() && valid_type_name(value) {
                Some(value.to_owned())
            } else {
                None
            }
        }
        Expr::Subscript(subscript) => type_name(&subscript.value),
        _ => dotted(expr),
    }
}

fn valid_type_name(value: &str) -> bool {
    !value.is_empty()
        && value.split('.').all(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
                && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        })
}

pub(crate) fn dotted(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", dotted(&attr.value)?, attr.attr)),
        _ => None,
    }
}
