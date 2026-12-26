enum Deferred<'a> {
    Function(&'a ruff_python_ast::StmtFunctionDef),
    Lambda(&'a ruff_python_ast::ExprLambda),
}

impl<'a> Reader<'a> {
    // Signatures run immediately. Bodies see the completed enclosing namespace.
    fn finish_scope(&mut self) {
        for body in std::mem::take(&mut self.deferred) {
            self.scopes.push(Scope::default());
            let params = match body {
                Deferred::Function(f) => Some(&*f.parameters),
                Deferred::Lambda(f) => f.parameters.as_deref(),
            };
            if let Some(params) = params {
                for param in params {
                    self.bind(param.name().as_str(), None);
                }
            }
            match body {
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
        if self.scopes.len() == 1 {
            self.file.exports.mutation(expr);
        }
        match expr {
            Expr::Named(named) if self.scopes.last().is_some_and(|s| s.comprehension) => {
                self.visit_expr(&named.value);
                if let Expr::Name(target) = &*named.target {
                    self.walrus(target.id.as_str());
                }
                return;
            }
            Expr::Call(call) if matches!(&*call.func, Expr::Lambda(_)) => {
                let outer = std::mem::take(&mut self.deferred);
                self.visit_expr(&call.func);
                let immediate = std::mem::replace(&mut self.deferred, outer);
                self.visit_arguments(&call.arguments);
                let outer = std::mem::replace(&mut self.deferred, immediate);
                self.finish_scope();
                self.deferred = outer;
                return;
            }
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
                self.deferred.push(Deferred::Lambda(lambda));
                return;
            }
            Expr::ListComp(list) => return self.comprehension(&list.generators, [&*list.elt]),
            Expr::SetComp(set) => return self.comprehension(&set.generators, [&*set.elt]),
            Expr::Generator(gen) => return self.comprehension(&gen.generators, [&*gen.elt]),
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

    fn comprehension(
        &mut self,
        generators: &'a [ruff_python_ast::Comprehension],
        values: impl IntoIterator<Item = &'a Expr>,
    ) {
        let outer = std::mem::take(&mut self.deferred);
        // Python evaluates only the outer iterable in the enclosing scope.
        for (i, generator) in generators.iter().enumerate() {
            self.visit_expr(&generator.iter);
            if i == 0 {
                self.scopes.push(Scope {
                    comprehension: true,
                    ..Scope::default()
                });
            }
            self.visit_expr(&generator.target);
            for condition in &generator.ifs {
                self.visit_expr(condition);
            }
        }
        for value in values {
            self.visit_expr(value);
        }
        self.finish_scope();
        self.deferred = outer;
        self.scopes.pop();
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
        use ruff_python_ast::Pattern;
        ruff_python_ast::visitor::walk_pattern(self, pattern);
        let capture = match pattern {
            Pattern::MatchAs(p) => p.name.as_ref(),
            Pattern::MatchStar(p) => p.name.as_ref(),
            Pattern::MatchMapping(p) => p.find_rest(),
            _ => None,
        };
        if let Some(name) = capture {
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
            class: true,
            ..Scope::default()
        });
        self.file.classes.push(class.name.to_string());
        self.visit_body(&class.body);
        if self.file.classes.len() > 1 && self.scopes.len() == self.file.classes.len() + 1 {
            self.file.nested.insert(self.file.classes.join("."));
        }
        self.file.classes.pop();
        self.scopes.pop();
        self.declaration(class.name.as_str());
    }
    fn function(&mut self, function: &'a ruff_python_ast::StmtFunctionDef) {
        // The parameter names only become local in the body.
        for decorator in &function.decorator_list {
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
        self.deferred.push(Deferred::Function(function));
    }
}

include!("python_attributes.rs");
