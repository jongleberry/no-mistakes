use super::{CheckFileFacts, ExportKey, ExportLookup, ImportRef, ImportedBindingKind};

impl ExportLookup<'_> {
    pub(in crate::codebase::check_facts::playwright_provenance) fn is_factory_result(
        &self,
        key: &ExportKey,
    ) -> bool {
        matches!(self.proof.get(key), Some(super::ExportProof::FactoryResult))
    }

    // Calls depend on their factory's export, but aren't aliases of it. Keep
    // their runner proof unknown even when a callee resolves to a test runner.
    pub(super) fn factory_proof(
        &self,
        facts: Option<&CheckFileFacts>,
        key: &ExportKey,
    ) -> (super::ExportProof, Vec<ExportKey>) {
        let target = facts.and_then(|file| {
            let boundary = file.server_route_client_boundary.as_ref()?;
            let binding = file
                .ts
                .exported_bindings
                .iter()
                .find(|b| b.exported == key.name.as_ref())?;
            let (_, callee) = boundary
                .client_results
                .iter()
                .find(|(name, _)| name == &binding.local)?;
            let import = file.ts.imported_bindings.iter().find(|b| {
                !b.is_type_only && b.kind != ImportedBindingKind::Namespace && &b.local == callee
            })?;
            self.local(
                &key.file,
                &ImportRef::new(&import.specifier, &import.imported),
            )
        });
        match target {
            Some(target) => (super::ExportProof::FactoryResult, vec![target]),
            None => (super::ExportProof::Unknown, Vec::new()),
        }
    }
}
