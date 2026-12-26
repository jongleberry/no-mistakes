impl Reader<'_> {
    fn record_attribute(
        &mut self,
        local: &str,
        parts: Vec<&str>,
        attr: &ruff_python_ast::ExprAttribute,
    ) {
        let root = self.lookup(local).cloned().flatten();
        let start = self.file.bound.get(local).copied().unwrap_or_default();
        let offset = attr.attr.start().to_usize();
        let name = attr.attr.to_string();
        let mut suffix = String::new();
        for part in parts {
            suffix.push('.');
            suffix.push_str(part);
        }
        for exits in &mut self.exits {
            if !exits.written.contains(local) {
                exits
                    .reads
                    .push((local.to_owned(), suffix.clone(), name.clone(), offset));
            }
        }
        if start < self.file.stars.len()
            && !self
                .scopes
                .iter()
                .skip(1)
                .any(|scope| scope.modules.contains_key(local))
        {
            self.file.attributes.push(super::Attribute {
                local: local.to_owned(),
                stars: self.file.stars[start..].to_vec(),
                fallback: root.map(|module| module + &suffix),
                suffix,
                name,
                line: (self.file.newlines.partition_point(|end| *end < offset) + 1) as u32,
            });
        } else if let Some(module) = root {
            self.file.record((module + &suffix, name), offset);
        }
    }
}

impl<'a> Reader<'a> {
    fn direct_call(&mut self, call: &'a ruff_python_ast::ExprCall) -> bool {
        let Expr::Name(name) = &*call.func else {
            return false;
        };
        if self.scopes.len() != 1 {
            return false;
        }
        let Some(position) = self.file.functions.get(name.id.as_str()) else {
            return false;
        };
        let Some((function, called)) = self.deferred.iter_mut().rev().find_map(|body| match body {
            Deferred::Function { definition, called }
                if definition.start().to_usize() == *position =>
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
        *called = true;
        self.visit_arguments(&call.arguments);
        let outer = std::mem::take(&mut self.deferred);
        self.scopes.push(Scope::default());
        for param in &*function.parameters {
            self.bind(param.name().as_str(), None);
        }
        self.visit_body(&function.body);
        self.finish_scope();
        self.deferred = outer;
        self.finish_executed_scope(!function.decorator_list.is_empty());
        true
    }

    fn finish_executed_scope(&mut self, decorated: bool) {
        let mut scope = self.scopes.pop().expect("executed scope");
        if self.scopes.len() != 1 {
            return;
        }
        for name in scope.globals {
            let binding = scope.modules.remove(&name).flatten();
            if scope.uncertain_globals.contains(&name)
                || (decorated && self.scopes[0].modules.get(&name) != Some(&binding))
            {
                self.bind(&name, None);
                self.file.uncertain.insert(name);
            } else if self.scopes[0].modules.get(&name) != Some(&binding) {
                self.bind(&name, binding);
                if let Some(import) = scope.global_imports.remove(&name) {
                    self.file.bindings.insert(name, import);
                }
            }
        }
    }
}

impl Reader<'_> {
    fn bind(&mut self, name: &str, module: Option<String>) {
        for exits in &mut self.exits {
            exits.written.insert(name.to_owned());
        }
        if self.scopes.len() == 1 {
            if name == "__all__" && module.is_some() {
                self.file.exports = super::exports::Exports::Unknown;
            }
            self.file.uncertain.remove(name);
            self.file.bindings.remove(name);
            self.file.functions.remove(name);
            self.file.declared.remove(name);
            self.file
                .bound
                .insert(name.to_owned(), self.file.stars.len());
        }
        let scope = self.scopes.last_mut().expect("module scope");
        scope.uncertain_globals.remove(name);
        scope.global_imports.remove(name);
        scope.modules.insert(name.to_owned(), module);
    }

    fn lookup(&self, name: &str) -> Option<&Option<String>> {
        self.scopes
            .iter()
            .rev()
            .enumerate()
            .filter(|(index, scope)| *index == 0 || !scope.class)
            .find_map(|(_, scope)| scope.modules.get(name))
    }
}

impl Reader<'_> {
    fn global(&mut self, stmt: &ruff_python_ast::StmtGlobal) {
        if self.scopes.len() > 1 {
            for name in &stmt.names {
                let module = self.scopes[0].modules.get(name.as_str()).cloned().flatten();
                self.bind(name.as_str(), module);
                self.scopes
                    .last_mut()
                    .expect("function scope")
                    .globals
                    .insert(name.to_string());
            }
        }
    }
}

impl Names {
    fn prefixes(&self) -> impl Iterator<Item = String> + '_ {
        self.prefixes
            .iter()
            .filter(|prefix| self.lines.keys().any(|(module, _)| module == *prefix))
            .cloned()
    }

    // Use the same reachable statements for import and reference edges.
    fn import(
        &mut self,
        module: String,
        alias: Option<&ruff_python_ast::Identifier>,
        absolute: bool,
    ) {
        if absolute {
            self.absolute.insert(module.clone());
        }
        if let Some(alias) = alias {
            self.imports.insert(format!("{alias}={module}"));
        }
        self.imports.insert(module);
    }

    pub(in super::super) fn imports(&mut self) -> (Vec<String>, Vec<String>) {
        let mut imports = std::mem::take(&mut self.imports);
        imports.extend(self.prefixes());
        (
            imports.into_iter().collect(),
            std::mem::take(&mut self.absolute).into_iter().collect(),
        )
    }
}
