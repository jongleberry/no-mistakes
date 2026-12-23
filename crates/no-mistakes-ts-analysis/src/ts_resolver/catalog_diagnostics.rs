impl TsConfigCatalog {
    pub fn diagnostics(&self) -> Vec<TsConfigDiagnostic> {
        let mut diagnostics = self.build_diagnostics.iter().cloned().collect::<Vec<_>>();
        diagnostics.extend(self.runtime_diagnostics());
        diagnostics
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
