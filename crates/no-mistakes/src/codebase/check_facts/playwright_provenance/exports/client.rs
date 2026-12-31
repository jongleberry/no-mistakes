use super::{CheckFileFacts, ExportKey, ExportLookup, ImportRef, ImportedBindingKind};
use crate::codebase::ts_source::facts::react_analysis::ClientKind;

impl ExportLookup<'_> {
    pub(in crate::codebase::check_facts::playwright_provenance) fn factory_result(
        &self,
        key: &ExportKey,
    ) -> Option<ClientKind> {
        match self.proof.get(key) {
            Some(super::ExportProof::FactoryResult(kind)) => Some(*kind),
            _ => None,
        }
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
            let (_, callee, kind) = boundary
                .client_results
                .iter()
                .find(|(name, _, _)| name == &binding.local)?;
            let import = file.ts.imported_bindings.iter().find(|b| {
                !b.is_type_only && b.kind != ImportedBindingKind::Namespace && &b.local == callee
            })?;
            self.local(
                &key.file,
                &ImportRef::new(&import.specifier, &import.imported),
            )
            .map(|target| (target, *kind))
        });
        match target {
            Some((target, kind)) => (super::ExportProof::FactoryResult(kind), vec![target]),
            None => (super::ExportProof::Unknown, Vec::new()),
        }
    }
}

// Start at the client definition and unwind factory calls and returns back
// toward the route. Neither operation is an identity re-export.
pub(in crate::codebase::check_facts::playwright_provenance) fn apply_conversions(
    mut value: Option<(ClientKind, bool)>,
    conversions: &[ClientKind],
) -> Option<(ClientKind, bool)> {
    for kind in conversions.iter().rev() {
        value = match (kind, value) {
            (ClientKind::Client, Some((ClientKind::Factory, true))) => {
                Some((ClientKind::Client, true))
            }
            (ClientKind::Client, Some((ClientKind::Factory, false))) => {
                Some((ClientKind::Uncertain, false))
            }
            (ClientKind::Factory, Some((ClientKind::Client, certain))) => {
                Some((ClientKind::Factory, certain))
            }
            (ClientKind::Uncertain, Some((ClientKind::Client, _)))
            | (ClientKind::Factory, Some((ClientKind::Uncertain, _))) => {
                Some((ClientKind::Factory, false))
            }
            (ClientKind::ForwardedFactory, Some((ClientKind::Factory, certain))) => {
                Some((ClientKind::Factory, certain))
            }
            _ => None,
        };
    }
    value
}

pub(in crate::codebase::check_facts::playwright_provenance) fn commonjs(
    file: &CheckFileFacts,
    key: &str,
) -> Option<(ClientKind, bool)> {
    let boundary = file.server_route_client_boundary.as_ref()?;
    boundary
        .commonjs_clients
        .iter()
        .find(|(name, _, _)| name == key || key == crate::ast::namespace_path::COMPUTED)
        .map(|(_, kind, certain)| (*kind, *certain))
}
