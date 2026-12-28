impl Reader<'_> {
    fn plain_import(&mut self, import: &ruff_python_ast::StmtImport) {
        for alias in &import.names {
            let name = alias.name.as_str();
            let local = alias.asname.as_ref().map_or(name, |a| a.as_str());
            self.file
                .import(name.to_owned(), alias.asname.as_ref(), true);
            self.bind(local, Some(name.to_owned()));
            if alias.asname.is_none() {
                if let Some((top, _)) = name.split_once('.') {
                    self.bind(top, Some(top.to_owned()));
                    self.file.prefixes.insert(top.to_owned());
                }
            }
        }
    }

    fn from(&mut self, import: &StmtImportFrom) {
        let mut module = import
            .module
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        if import.level > 0 {
            let relative = ".".repeat(import.level as usize) + &module;
            let Some(target) = resolve_relative(&relative, self.path, self.root) else {
                return;
            };
            module = prefix_package(self.package, target);
            self.file
                .relative_modules
                .insert(import.start().to_u32(), module.clone());
            if import.module.is_none() {
                self.file.relative.insert(module.clone());
            }
        }
        if !module.is_empty() {
            self.file.import(module.clone(), None, import.level == 0);
        }
        for alias in &import.names {
            let name = alias.name.as_str();
            self.postponed |= module == "__future__" && name == "annotations";
            if name == "*" {
                self.file.stars.push(module.clone());
                continue;
            }
            self.file.import(
                format!("{module}.{name}"),
                alias.asname.as_ref(),
                import.level == 0,
            );
            let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            self.bind(local, Some(format!("{module}.{name}")));
            let binding = (module.clone(), name.to_owned());
            if self.scopes.len() == 1 {
                self.file.bindings.insert(local.to_owned(), binding.clone());
            } else if let Some(scope) = self.scopes.last_mut().filter(|s| s.globals.contains(local))
            {
                scope
                    .global_imports
                    .insert(local.to_owned(), binding.clone());
            }
            self.file.record(binding, alias.start().to_usize());
        }
    }

    fn declaration(&mut self, name: &str) {
        self.bind(name, None);
        if self.scopes.len() == 1 {
            self.file.declared.insert(name.to_owned());
        }
    }
}
