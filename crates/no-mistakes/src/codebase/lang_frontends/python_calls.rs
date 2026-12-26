impl<'a> Reader<'a> {
    fn immediate_lambda(&mut self, call: &'a ruff_python_ast::ExprCall) -> bool {
        let Expr::Lambda(lambda) = &*call.func else {
            return false;
        };
        if let Some(params) = &lambda.parameters {
            self.visit_parameters(params);
        }
        self.visit_arguments(&call.arguments);
        let pending = self.deferred.len();
        self.scopes.push(Scope {
            lambda: true,
            executing: self.executing(),
            ..Scope::default()
        });
        if let Some(params) = &lambda.parameters {
            for param in &**params {
                self.bind(param.name().as_str(), None);
            }
        }
        self.visit_expr(&lambda.body);
        self.finish_nested(pending);
        self.finish_executed_scope(false);
        true
    }

    fn direct_call(&mut self, call: &'a ruff_python_ast::ExprCall) -> bool {
        let Expr::Name(name) = &*call.func else {
            return false;
        };
        if self.annotation
            || !self.executing()
            || self.scopes.last().is_some_and(|scope| {
                self.scopes.len() > 1 && scope.modules.contains_key(name.id.as_str())
            })
        {
            return false;
        }
        let Some(position) = self.file.functions.get(name.id.as_str()) else {
            return false;
        };
        // A nested call can replace the function before the outer call returns.
        if self
            .scopes
            .iter()
            .any(|scope| scope.global_writes.contains_key(name.id.as_str()))
        {
            return false;
        }
        let position = *position;
        // Star providers are linked after parsing. Until then the local
        // function may have been replaced, just like a decorated callable.
        let shadowed = self
            .file
            .bound
            .get(name.id.as_str())
            .is_some_and(|index| *index < self.file.stars.len());
        if self.active_calls.contains(&position) {
            return false;
        }
        let Some((function, called)) = self.deferred.iter_mut().rev().find_map(|body| match body {
            Deferred::Function { definition, called }
                if definition.start().to_usize() == position =>
            {
                Some((*definition, called))
            }
            _ => None,
        }) else {
            return false;
        };
        // Creating a coroutine or generator does not execute its body.
        if function.is_async
            || ruff_python_ast::helpers::any_over_body(&function.body, |expr| {
                matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_))
            })
        {
            return false;
        }
        // A small acyclic call tree can expand exponentially. Bound the
        // number of body visits by source size and cap the native stack.
        if self.active_calls.len() >= 32 || self.remaining_calls == 0 {
            self.file.incomplete_calls = true;
            return false;
        }
        self.remaining_calls -= 1;
        *called = true;
        self.visit_arguments(&call.arguments);
        let pending = self.deferred.len();
        self.active_calls.insert(position);
        self.call_names.push(name.id.to_string());
        let exports = self.file.exports.clone();
        self.scopes.push(Scope {
            executing: true,
            ..Scope::default()
        });
        for param in &*function.parameters {
            self.bind(param.name().as_str(), None);
        }
        self.visit_body(&function.body);
        // A return bypasses later writes, even when another arm falls through.
        let returns = std::mem::take(&mut self.scopes.last_mut().expect("function").returns);
        if !returns.is_empty() {
            let mut joined = Branch::save(self);
            for exit in returns {
                joined.merge(exit, self);
            }
            joined.restore(self);
        }
        self.finish_nested(pending);
        self.active_calls.remove(&position);
        self.call_names.pop();
        let decorated = shadowed || !function.decorator_list.is_empty();
        if decorated && self.file.exports != exports {
            self.file.exports = super::exports::Exports::Unknown;
        }
        self.finish_executed_scope(decorated);
        true
    }

    fn finish_nested(&mut self, pending: usize) {
        let nested = self.deferred.split_off(pending);
        let outer = std::mem::replace(&mut self.deferred, nested);
        self.finish_scope();
        self.deferred = outer;
    }

    fn finish_executed_scope(&mut self, decorated: bool) {
        let mut scope = self.scopes.pop().expect("executed scope");
        if !self.executing() {
            return;
        }
        for (name, binding) in scope.global_writes {
            // Both a function and its non-module replacement have no module alias.
            let changed = self.file.functions.contains_key(&name)
                || self.global_binding(&name).and_then(Option::as_ref) != binding.as_ref();
            let uncertain = scope.uncertain_globals.contains(&name) || (decorated && changed);
            if self.scopes.len() > 1 {
                if changed || uncertain {
                    let parent = self.scopes.last_mut().expect("executing scope");
                    parent.global_writes.insert(name.clone(), binding);
                    parent.global_imports.remove(&name);
                    if let Some(import) = scope.global_imports.remove(&name) {
                        parent.global_imports.insert(name.clone(), import);
                    }
                    if uncertain {
                        parent.uncertain_globals.insert(name);
                    } else {
                        parent.uncertain_globals.remove(&name);
                    }
                }
                continue;
            }
            if uncertain {
                self.bind(&name, None);
                self.file.uncertain.insert(name);
            } else if changed {
                self.bind(&name, binding);
                if let Some(import) = scope.global_imports.remove(&name) {
                    self.file.bindings.insert(name, import);
                }
            }
        }
    }
}

impl Reader<'_> {
    fn executing(&self) -> bool {
        self.scopes.len() == 1 || self.scopes.last().is_some_and(|scope| scope.executing)
    }

    fn global_binding(&self, name: &str) -> Option<&Option<String>> {
        self.scopes
            .iter()
            .skip(1)
            .rev()
            .find_map(|scope| scope.global_writes.get(name))
            .or_else(|| self.scopes[0].modules.get(name))
    }

    fn writes_exports(&self) -> bool {
        self.scopes.len() == 1
            || self
                .scopes
                .last()
                .is_some_and(|scope| scope.executing && scope.globals.contains("__all__"))
    }
}
