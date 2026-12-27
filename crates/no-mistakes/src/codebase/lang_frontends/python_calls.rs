// Creating a coroutine or generator does not execute its body.
fn runs_body(function: &StmtFunctionDef) -> bool {
    !function.is_async
        && !ruff_python_ast::helpers::any_over_body(&function.body, |expr| {
            matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_))
        })
}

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
        if self.annotation || !self.executing() || self.lookup_binding(name.id.as_str()).1 != 0 {
            return false;
        }
        let Some(position) = self.file.functions.get(name.id.as_str()) else {
            if self.possible.contains_key(name.id.as_str()) && self.in_deferred_body() {
                self.visit_arguments(&call.arguments);
                self.invalidate_globals(self.possible[name.id.as_str()].iter().copied().collect());
                return true;
            }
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
        let function = self.definitions[&position];
        if !runs_body(function) {
            return false;
        }
        // A small acyclic call tree can expand exponentially. Bound the
        // number of body visits by source size and cap the native stack.
        if self.active_calls.contains(&position)
            || self.active_calls.len() >= 32
            || self.remaining_calls == 0
        {
            self.visit_arguments(&call.arguments);
            self.file.incomplete_calls |= self.invalidate_globals(vec![position]);
            return true;
        }
        self.remaining_calls -= 1;
        if !self.in_deferred_body() {
            self.called.insert(position);
        }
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
            let old = self.visible_global(&name, self.scopes.len());
            let new = Global::written(&binding, scope.global_imports.get(&name));
            let guards = scope.guards.remove(&name);
            let changed = old != new || guards.as_ref() != self.scopes[0].guards.get(&name);
            let uncertain = scope.uncertain_globals.contains(&name)
                || (decorated && old.ambiguous_provider(&new));
            if self.scopes.len() > 1 {
                if changed || uncertain {
                    let parent = self.scopes.last_mut().expect("executing scope");
                    parent.global_writes.insert(name.clone(), binding);
                    parent.guards.remove(&name);
                    if let Some(paths) = guards {
                        parent.guards.insert(name.clone(), paths);
                    }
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
                if let Some(paths) = guards {
                    self.scopes[0].guards.insert(name.clone(), paths);
                }
                if let Some(import) = scope.global_imports.remove(&name) {
                    self.file.bindings.insert(name, import);
                }
            }
        }
    }
}

impl Reader<'_> {
    fn executing(&self) -> bool {
        self.scopes.len() == 1
            || self
                .scopes
                .last()
                .is_some_and(|scope| scope.executing || scope.deferred_body)
    }

    fn in_deferred_body(&self) -> bool {
        self.scopes.iter().any(|scope| scope.deferred_body)
    }

    fn writes_exports(&self) -> bool {
        self.scopes.len() == 1
            || self.scopes.last().is_some_and(|scope| {
                scope.executing && scope.globals.contains("__all__") && !self.in_deferred_body()
            })
    }
}

include!("python_effects.rs");
