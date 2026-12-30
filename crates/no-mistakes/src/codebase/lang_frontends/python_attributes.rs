impl Reader<'_> {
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

    fn record_attribute(
        &mut self,
        local: &str,
        parts: Vec<&str>,
        attr: &ruff_python_ast::ExprAttribute,
    ) {
        let (root, owner) = self.lookup_binding(local);
        let root = root.cloned();
        if owner == 0
            && root.is_none()
            && self.in_deferred_body()
            && self
                .scopes
                .iter()
                .rev()
                .find(|scope| scope.global_writes.contains_key(local))
                .is_some_and(|scope| scope.uncertain_globals.contains(local))
        {
            self.file.uncertain.insert(local.to_owned());
        }
        let start = self.file.bound.get(local).copied().unwrap_or_default();
        let offset = attr.attr.start().to_usize();
        let name = attr.attr.to_string();
        let mut suffix = String::new();
        for part in parts {
            suffix.push('.');
            suffix.push_str(part);
        }
        for exits in &mut self.exits {
            if (owner == 0 || owner == exits.scope)
                && !exits.written.contains(&(owner, local.to_owned()))
            {
                exits.reads.push(TrackedRead {
                    local: local.to_owned(),
                    suffix: suffix.clone(),
                    name: name.clone(),
                    offset,
                    owner,
                    callees: self.call_names[exits.call_depth..].to_vec(),
                });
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

include!("python_calls.rs");

impl Reader<'_> {
    fn bind(&mut self, name: &str, module: Option<String>) {
        let last = self.scopes.last_mut().expect("module scope");
        last.guards.remove(name);
        if module.as_deref() != Some("<router>") {
            last.fastapi_locals.remove(name);
        }
        let index = self.scopes.len() - 1;
        let owner = if self.scopes[index].globals.contains(name) {
            0
        } else {
            index
        };
        for exits in &mut self.exits {
            if owner == 0 || owner == exits.scope {
                exits.written.insert((owner, name.to_owned()));
            }
        }
        if self.scopes.len() == 1 {
            if name == "__all__" && provider(module.as_ref()).is_some() {
                self.file.exports = super::exports::Exports::Unknown;
            }
            self.file.uncertain.remove(name);
            self.file.bindings.remove(name);
            self.file.functions.remove(name);
            self.possible.remove(name);
            self.file.declared.remove(name);
            self.file
                .bound
                .insert(name.to_owned(), self.file.stars.len());
        }
        let scope = self.scopes.last_mut().expect("module scope");
        scope.factories.remove(name);
        if scope.globals.contains(name) {
            scope.global_writes.insert(name.to_owned(), module);
            scope.uncertain_globals.remove(name);
            scope.global_imports.remove(name);
        } else {
            scope.modules.insert(name.to_owned(), module);
        }
    }

    // Patch provenance travels with lexical bindings but does not turn a
    // parameter or string into an imported task, route or module.
    fn lookup_binding(&self, name: &str) -> (Option<&String>, usize) {
        let (binding, owner) = self.patch_binding(name);
        (provider(binding), owner)
    }

    fn patch_binding(&self, name: &str) -> (Option<&String>, usize) {
        for (depth, scope) in self.scopes.iter().rev().enumerate() {
            if depth == 0 || !scope.class {
                if depth + 1 == self.scopes.len() || scope.globals.contains(name) {
                    break;
                }
                if let Some(binding) = scope.modules.get(name) {
                    return (binding.as_ref(), self.scopes.len() - depth - 1);
                }
            }
            // A called module function cannot close over its caller's locals.
            if scope.executing && !scope.lambda && !scope.class && !scope.comprehension {
                break;
            }
        }
        let global = self.visible_global(name, self.scopes.len());
        (global.module, 0)
    }
}

impl Reader<'_> {
    fn global(&mut self, stmt: &ruff_python_ast::StmtGlobal) {
        if self.scopes.len() > 1 {
            for name in &stmt.names {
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

include!("python_replay.rs");
