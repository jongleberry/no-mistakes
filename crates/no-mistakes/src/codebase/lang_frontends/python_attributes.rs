impl Reader<'_> {
    fn record_attribute(
        &mut self,
        local: &str,
        parts: Vec<&str>,
        attr: &ruff_python_ast::ExprAttribute,
    ) {
        let (root, is_global) = self.lookup_binding(local);
        let root = root.cloned().flatten();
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
                exits.reads.push(TrackedRead {
                    local: local.to_owned(),
                    suffix: suffix.clone(),
                    name: name.clone(),
                    offset,
                    is_global,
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
        if scope.globals.contains(name) {
            scope.global_writes.insert(name.to_owned(), module);
            scope.uncertain_globals.remove(name);
            scope.global_imports.remove(name);
        } else {
            scope.modules.insert(name.to_owned(), module);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Option<String>> {
        self.lookup_binding(name).0
    }

    fn lookup_binding(&self, name: &str) -> (Option<&Option<String>>, bool) {
        for (depth, scope) in self.scopes.iter().rev().enumerate() {
            if depth == 0 || !scope.class {
                if scope.globals.contains(name) {
                    return (self.global_binding(name), true);
                }
                if let Some(binding) = scope.modules.get(name) {
                    return (Some(binding), depth + 1 == self.scopes.len());
                }
            }
            // A called module function cannot close over its caller's locals.
            if scope.executing && !scope.lambda && !scope.class && !scope.comprehension {
                return (self.global_binding(name), true);
            }
        }
        (None, true)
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

struct TrackedRead {
    local: String,
    suffix: String,
    name: String,
    offset: usize,
    is_global: bool,
    callees: Vec<String>,
}

impl Exits {
    fn at(call_depth: usize) -> Self {
        Self {
            call_depth,
            ..Self::default()
        }
    }

    fn repeat_reads(
        &self,
        file: &mut Names,
        bindings: &BTreeMap<String, Option<String>>,
        global_only: bool,
        retired: impl Fn(&str) -> bool,
    ) {
        for read in &self.reads {
            if (global_only && !read.is_global)
                || read.callees.iter().any(|callee| retired(callee))
            {
                continue;
            }
            if let Some(Some(module)) = bindings.get(&read.local) {
                file.record((module.clone() + &read.suffix, read.name.clone()), read.offset);
            }
        }
    }
}
