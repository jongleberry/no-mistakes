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

    /// Select a config for each of `files` again and return the ambiguities,
    /// without recording them. A graph records them only for the caller that
    /// builds it, so a caller that can reuse a graph must ask here. Only the
    /// covering catalog is shared that way; any other returns none.
    pub fn ambiguities<'a>(
        &self,
        files: impl IntoIterator<Item = &'a Path>,
    ) -> Vec<TsConfigDiagnostic> {
        if !self.covering_ownership {
            return Vec::new();
        }
        let found = std::cell::RefCell::new(BTreeSet::new());
        for file in files.into_iter().filter(|file| is_config_source(file, true)) {
            self.select(file, real_path, &|file, candidates| {
                found.borrow_mut().insert(self.ambiguity(file, candidates));
            });
        }
        found.into_inner().into_iter().collect()
    }

    /// Record the ambiguities that belong in one report. `graph` holds those of
    /// every file in the graph: a rooted folder is reported whatever the query,
    /// as in the legacy catalog. `read` holds the ambiguities that can change
    /// the answer of the report, including a folder that only the scan found.
    pub fn scope_ambiguities(&self, graph: &[TsConfigDiagnostic], read: &[TsConfigDiagnostic]) {
        if !self.covering_ownership {
            return;
        }
        let mut diagnostics = self
            .diagnostics
            .lock()
            .expect("tsconfig catalog diagnostics mutex poisoned");
        diagnostics.retain(|diagnostic| !self.is_scanned_ambiguity(diagnostic));
        let rooted = graph.iter().filter(|diagnostic| !self.is_scanned_ambiguity(diagnostic));
        let scanned = read.iter().filter(|diagnostic| self.is_scanned_ambiguity(diagnostic));
        diagnostics.extend(rooted.chain(scanned).cloned());
    }

    /// Drop the ambiguities of `files` in folders that only the scan found, for
    /// files that resolve the same way under any config. An ambiguity in a
    /// rooted folder stays, as in the legacy catalog.
    pub fn drop_scanned_ambiguities<'a>(
        &self,
        diagnostics: &mut Vec<TsConfigDiagnostic>,
        files: impl IntoIterator<Item = &'a Path>,
    ) {
        if !diagnostics.iter().any(|diagnostic| self.is_scanned_ambiguity(diagnostic)) {
            return;
        }
        let dropped = self.ambiguities(files).into_iter().collect::<BTreeSet<_>>();
        diagnostics.retain(|diagnostic| {
            !dropped.contains(diagnostic) || !self.is_scanned_ambiguity(diagnostic)
        });
    }

    /// The tsconfig problems behind `files` alone, whatever was resolved before.
    /// Problems of rooted configs always count, unless there is no file.
    pub fn diagnostics_for(&self, files: &[&Path]) -> Vec<TsConfigDiagnostic> {
        if files.is_empty() {
            return Vec::new();
        }
        let mut diagnostics = self.build_diagnostics.iter().cloned().collect::<BTreeSet<_>>();
        diagnostics.extend(self.held_diagnostics(files.iter().copied()));
        diagnostics.extend(self.ambiguities(files.iter().copied()));
        diagnostics.into_iter().collect()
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
