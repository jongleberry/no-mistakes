impl TsConfigCatalog {
    pub fn diagnostics(&self) -> Vec<TsConfigDiagnostic> {
        let mut diagnostics = self.build_diagnostics.iter().cloned().collect::<Vec<_>>();
        diagnostics.extend(self.runtime_diagnostics());
        diagnostics
    }

    /// The diagnostics that belong in every report of a request: those of the
    /// build, and the ambiguities found while preparing it. Preparation also
    /// reads runner configs in folders that only the scan found. A report names
    /// such a folder when it reads a file there, not always.
    pub fn request_diagnostics(&self) -> Vec<TsConfigDiagnostic> {
        let mut diagnostics = self.diagnostics();
        diagnostics.retain(|diagnostic| !self.is_scanned_ambiguity(diagnostic));
        diagnostics
    }

    /// Building a graph selects a config for every test file, wherever it is.
    /// Keep the ambiguities of folders that only the scan found for `files`, the
    /// ones a report read. They are selected again because a report can reuse a
    /// graph that another one built.
    pub fn scope_scanned_ambiguities<'a>(&self, files: impl IntoIterator<Item = &'a Path>) {
        if !self.covering_ownership {
            return;
        }
        self.diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned")
            .retain(|diagnostic| !self.is_scanned_ambiguity(diagnostic));
        for file in files.into_iter().filter(|file| is_config_source(file, true)) {
            self.select(file, &|file, candidates| {
                if !candidates.iter().any(|index| self.configs[*index].rooted) {
                    self.ambiguous(file, candidates);
                }
            });
        }
    }

    fn is_scanned_ambiguity(&self, diagnostic: &TsConfigDiagnostic) -> bool {
        diagnostic.kind == TsConfigDiagnosticKind::AmbiguousOwnership
            && !self
                .configs
                .iter()
                .any(|config| config.rooted && diagnostic.candidates.contains(&config.path))
    }

    pub fn runtime_diagnostics(&self) -> Vec<TsConfigDiagnostic> {
        self.diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned")
            .iter()
            .cloned()
            .collect()
    }

    pub fn clear_runtime_diagnostics(&self) {
        self.diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned")
            .clear();
    }

    /// Run `compute` with a private runtime-diagnostic set so concurrent
    /// reports cannot clear or snapshot each other's resolver diagnostics.
    pub fn isolate_runtime_diagnostics<T>(
        &self,
        compute: impl FnOnce() -> T,
    ) -> (T, Vec<TsConfigDiagnostic>) {
        let _gate = self
            .runtime_diagnostics_gate
            .lock()
            .expect("tsconfig catalog diagnostics gate poisoned");
        let previous = self.runtime_diagnostics();
        self.clear_runtime_diagnostics();
        let result = compute();
        let produced = self.runtime_diagnostics();
        *self
            .diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned") =
            previous.into_iter().collect();
        (result, produced)
    }

}
