include!("python_comprehensions.rs");
enum Deferred<'a> {
    Generator(&'a ruff_python_ast::ExprGenerator),
    Function(&'a ruff_python_ast::StmtFunctionDef),
    Lambda(&'a ruff_python_ast::ExprLambda),
}

impl<'a> Reader<'a> {
    // Signatures run immediately. Bodies see the completed enclosing namespace.
    fn finish_scope(&mut self) {
        for body in std::mem::take(&mut self.deferred) {
            // An import-time call does not consume a function that remains callable.
            if let Deferred::Function(f) = &body {
                let position = f.start().to_usize();
                let name = f.name.as_str();
                if self.called.contains(&position)
                    && self.file.functions.get(name) != Some(&position)
                    && !self
                        .possible
                        .get(name)
                        .is_some_and(|set| set.contains(&position))
                {
                    continue;
                }
            }
            self.scopes.push(Scope {
                deferred_body: matches!(body, Deferred::Function(_)) && self.has_globals,
                ..Scope::default()
            });
            let pytest = matches!(&body, Deferred::Function(f) if f.name.starts_with("test") || !f.decorator_list.is_empty());
            let params = match body {
                Deferred::Generator(_) => None,
                Deferred::Function(f) => Some(&*f.parameters),
                Deferred::Lambda(f) => f.parameters.as_deref(),
            };
            if let Some(params) = params {
                for param in params {
                    let name = param.name().as_str();
                    self.bind(
                        name,
                        (pytest && name == "monkeypatch").then(|| "<monkeypatch>".into()),
                    );
                }
            }
            match body {
                Deferred::Generator(gen) => self.comprehension_body(&gen.generators, [&*gen.elt]),
                Deferred::Function(f) => self.visit_body(&f.body),
                Deferred::Lambda(f) => self.visit_expr(&f.body),
            }
            self.finish_scope();
            self.scopes.pop();
        }
    }

    fn handler(&mut self, handler: &'a ruff_python_ast::ExceptHandler) {
        let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
        if let Some(kind) = &handler.type_ {
            self.visit_expr(kind);
        }
        if let Some(name) = &handler.name {
            self.bind(name.as_str(), None);
        }
        self.visit_body(&handler.body);
        // Python deletes the exception target on exit, even if previously bound.
        if let Some(name) = &handler.name {
            self.bind(name.as_str(), None);
        }
    }

    fn expression(&mut self, expr: &'a Expr) {
        if self.writes_exports() {
            self.file.exports.mutation(expr);
        }
        match expr {
            Expr::BoolOp(op) => return self.boolean(op),
            Expr::If(branch) => return self.conditional_expression(branch),
            Expr::Named(named) if self.scopes.last().is_some_and(|s| s.comprehension) => {
                self.visit_expr(&named.value);
                if let Expr::Name(target) = &*named.target {
                    self.walrus(target.id.as_str());
                }
                return;
            }
            Expr::Call(call) if self.immediate_lambda(call) => return,
            Expr::Call(call) if self.direct_call(call) => return,
            Expr::Call(call) => self.string_target(call),
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
                self.deferred.push(Deferred::Lambda(lambda));
                return;
            }
            Expr::ListComp(list) => return self.comprehension(&list.generators, [&*list.elt]),
            Expr::SetComp(set) => return self.comprehension(&set.generators, [&*set.elt]),
            Expr::Generator(gen) => {
                self.visit_expr(&gen.generators[0].iter);
                self.deferred.push(Deferred::Generator(gen));
                return;
            }
            Expr::DictComp(dict) => {
                let values = dict.key.as_deref().into_iter().chain([&*dict.value]);
                return self.comprehension(&dict.generators, values);
            }
            Expr::Name(name) if name.ctx.is_store() || name.ctx.is_del() => {
                self.bind(name.id.as_str(), None);
            }
            Expr::Name(name) if name.ctx.is_load() && !self.file.stars.is_empty() => {
                let local = name.id.as_str();
                let shadowed = self
                    .scopes
                    .iter()
                    .skip(1)
                    .any(|scope| scope.modules.contains_key(local));
                let start = self.file.bound.get(local).copied().unwrap_or_default();
                if !shadowed && start < self.file.stars.len() && !local.starts_with('_') {
                    self.file.star_load(local, start, name.start().to_usize());
                }
            }
            Expr::Attribute(attr) => self.attribute(attr),
            _ => {}
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }

    fn attribute(&mut self, attr: &ruff_python_ast::ExprAttribute) {
        let mut base = attr.value.as_ref();
        let mut parts = Vec::new();
        while let Expr::Attribute(part) = base {
            parts.push(part.attr.as_str());
            base = &part.value;
        }
        let Expr::Name(name) = base else { return };
        parts.reverse();
        self.record_attribute(name.id.as_str(), parts, attr);
    }
}

impl<'a> Reader<'a> {
    fn pattern(&mut self, pattern: &'a ruff_python_ast::Pattern) {
        ruff_python_ast::visitor::walk_pattern(self, pattern);
        if let Some(name) = pattern_capture(pattern) {
            self.bind(name.as_str(), None);
        }
    }
}

impl<'a> Reader<'a> {
    fn class(&mut self, class: &'a ruff_python_ast::StmtClassDef) {
        for decorator in &class.decorator_list {
            self.visit_decorator(decorator);
        }
        if let Some(params) = &class.type_params {
            self.visit_type_params(params);
        }
        if let Some(args) = &class.arguments {
            self.visit_arguments(args);
        }
        self.scopes.push(Scope {
            executing: self.executing(),
            class: true,
            ..Scope::default()
        });
        self.file.classes.push(class.name.to_string());
        self.visit_body(&class.body);
        if self.file.classes.len() > 1 && self.scopes.len() == self.file.classes.len() + 1 {
            self.file.nested.insert(self.file.classes.join("."));
        }
        self.file.classes.pop();
        self.finish_executed_scope(false);
        self.declaration(class.name.as_str());
    }
    fn function(&mut self, function: &'a ruff_python_ast::StmtFunctionDef) {
        // The parameter names only become local in the body.
        for decorator in &function.decorator_list {
            self.route(&decorator.expression, function.name.as_str());
            self.visit_decorator(decorator);
        }
        if let Some(params) = &function.type_params {
            self.visit_type_params(params);
        }
        self.visit_parameters(&function.parameters);
        if let Some(returns) = &function.returns {
            self.visit_annotation(returns);
        }
        self.declaration(function.name.as_str());
        if self.scopes.len() == 1 {
            self.definitions
                .insert(function.start().to_usize(), function);
            self.file
                .functions
                .insert(function.name.to_string(), function.start().to_usize());
        }
        self.deferred.push(Deferred::Function(function));
    }
}

include!("python_attributes.rs");

include!("python_short_circuit.rs");
