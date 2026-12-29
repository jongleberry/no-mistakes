impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ClassDef(class) => self.class(class),
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::Assign(assign) => {
                let owner = self.constructor_value(&assign.value);
                for target in &assign.targets {
                    self.bind_target(target, owner.clone(), stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            Stmt::AnnAssign(assign) => {
                let owner = self
                    .annotation_type(&assign.annotation)
                    .or_else(|| assign.value.as_deref().and_then(|value| self.constructor_value(value)));
                self.bind_target(&assign.target, owner, stmt.start().to_u32());
                walk_stmt(self, stmt);
            }
            Stmt::AugAssign(assign) => {
                self.bind_target(&assign.target, None, stmt.start().to_u32());
                walk_stmt(self, stmt);
            }
            Stmt::Delete(delete) => {
                for target in &delete.targets {
                    self.bind_target(target, None, stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            Stmt::For(loop_) => {
                self.bind_target(&loop_.target, None, stmt.start().to_u32());
                walk_stmt(self, stmt);
            }
            Stmt::With(with) => {
                for item in &with.items {
                    if let Some(target) = &item.optional_vars {
                        self.bind_target(target, None, stmt.start().to_u32());
                    }
                }
                walk_stmt(self, stmt);
            }
            Stmt::Try(block) => {
                for handler in &block.handlers {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
                    if let Some(name) = &handler.name {
                        self.bind(name.as_str(), None, stmt.start().to_u32());
                    }
                }
                walk_stmt(self, stmt);
            }
            Stmt::Match(match_) => {
                for case in &match_.cases {
                    self.bind_pattern(&case.pattern, stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            Stmt::If(_) | Stmt::While(_) => walk_stmt(self, stmt),
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let (local, target) = alias.asname.as_ref().map_or_else(
                        || {
                            (
                                name.split('.').next().unwrap(),
                                name.split('.').next().unwrap().to_owned(),
                            )
                        },
                        |asname| (asname.as_str(), name.to_owned()),
                    );
                    self.bind_import(local, target, stmt.start().to_u32());
                }
                walk_stmt(self, stmt);
            }
            Stmt::ImportFrom(import) => {
                let module = import.module.as_ref().map(|name| name.as_str()).unwrap_or("");
                for alias in &import.names {
                    if alias.name.as_str() == "*" {
                        self.bind_wildcard_import();
                    } else {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                        let target = if import.level == 0 {
                            if module.is_empty() {
                                alias.name.to_string()
                            } else {
                                format!("{module}.{}", alias.name)
                            }
                        } else {
                            let relative = format!("{}{}", ".".repeat(import.level as usize), module);
                            self.relative_modules
                                .get(&import.start().to_u32())
                                .map_or_else(
                                    || format!("{}.{}", relative, alias.name),
                                    |resolved| {
                                        if resolved.is_empty() {
                                            alias.name.to_string()
                                        } else {
                                            format!("{}.{}", resolved, alias.name)
                                        }
                                    },
                                )
                        };
                        self.bind_import(local, target, stmt.start().to_u32());
                    }
                }
                walk_stmt(self, stmt);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(call) => {
                self.call(call);
                walk_expr(self, expr);
            }
            Expr::Named(named) => {
                self.bind_target(&named.target, None, expr.start().to_u32());
                walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    for parameter in parameters.iter_non_variadic_params() {
                        if let Some(default) = parameter.default() {
                            self.visit_expr(default);
                        }
                    }
                }
                self.scopes.push(Scope::default());
                if let Some(parameters) = &lambda.parameters {
                    for parameter in parameters {
                        self.bind(parameter.name().as_str(), None, parameter.start().to_u32());
                    }
                }
                self.visit_expr(&lambda.body);
                self.scopes.pop();
            }
            Expr::ListComp(comprehension) => self.comprehension(&comprehension.generators, expr),
            Expr::SetComp(comprehension) => self.comprehension(&comprehension.generators, expr),
            Expr::Generator(comprehension) => self.comprehension(&comprehension.generators, expr),
            Expr::DictComp(comprehension) => self.comprehension(&comprehension.generators, expr),
            _ => walk_expr(self, expr),
        }
    }
}

