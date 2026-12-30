impl Reader<'_> {
    fn class(&mut self, class: &StmtClassDef) {
        for decorator in &class.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        if let Some(type_params) = &class.type_params {
            self.visit_type_params(type_params);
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
            self.bind_class_constructor(class, &name);
            let declarations = DeclarationScan::read(&class.body);
            self.scopes.push(Scope {
                class: true,
                global_names: declarations.globals,
                nonlocal_names: declarations.nonlocals,
                ..Scope::default()
            });
            self.classes.push(name);
            self.definition_path.push(class.name.to_string());
            for stmt in &class.body {
                self.visit_stmt(stmt);
            }
            self.definition_path.pop();
            self.classes.pop();
            self.scopes.pop();
            return;
        }
        let mut info = PythonClass {
            name: name.clone(),
            generic: class.type_params.is_some(),
            ..PythonClass::default()
        };
        if let Some(arguments) = &class.arguments {
            info.explicit_metaclass = arguments
                .keywords
                .iter()
                .any(|keyword| keyword.arg.as_deref() == Some("metaclass"));
            for base in &arguments.args {
                if let Some((base, subscripted)) = base_type(base) {
                    if let Some(base) = self.type_string_in_scope(&base, true) {
                        info.generic |= matches!(
                            &base,
                            PythonTypeRef::Module(module) if module == "typing.Generic"
                        );
                        info.bases.push(if subscripted {
                            PythonTypeRef::Subscripted(Box::new(base))
                        } else {
                            base
                        });
                    } else {
                        info.unknown_bases = true;
                    }
                } else {
                    info.unknown_bases = true;
                }
            }
        }
        collect_class_members(&mut info, &class.body, false);
        self.symbols.classes.push(info);
        self.classes.push(name.clone());
        self.definition_path.push(class.name.to_string());
        let declarations = DeclarationScan::read(&class.body);
        self.scopes.push(Scope {
            class: true,
            global_names: declarations.globals,
            nonlocal_names: declarations.nonlocals,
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
        self.bind_class_constructor(class, &name);
    }

    fn bind_class_constructor(&mut self, class: &StmtClassDef, name: &str) {
        if class.decorator_list.is_empty() {
            self.bind_class(class.name.as_str(), name.to_owned(), class.start().to_u32());
        } else {
            self.bind(class.name.as_str(), None, class.start().to_u32());
        }
    }
}
