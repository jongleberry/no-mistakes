//! What type annotations need: imports and exports that have no value, and typed parameters.

use crate::codebase::dependencies::extract::{
    ExportedBinding, ImportedBinding, ImportedBindingKind, ValueFlowFacts, ValueType,
};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_rules::held_client::model::{
    ExportBinding, FileId, ImportBinding, ImportKind, TypedParameter,
};

pub(super) fn project_imports<'a>(
    bindings: impl Iterator<Item = &'a ImportedBinding>,
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> FxHashMap<String, ImportBinding> {
    bindings
        .map(|b| {
            let kind = match b.kind {
                ImportedBindingKind::Named => ImportKind::Named,
                ImportedBindingKind::Default => ImportKind::Default,
                ImportedBindingKind::Namespace => ImportKind::Namespace,
            };
            (
                b.local.clone(),
                ImportBinding {
                    target_file: resolve_spec(&b.specifier),
                    specifier: b.specifier.clone(),
                    imported: b.imported.clone(),
                    kind,
                },
            )
        })
        .collect()
}

/// The value exports, then the names that only `export type` passes on.
pub(super) fn project_exports(
    values: &[ExportedBinding],
    types: &[ExportedBinding],
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> Vec<ExportBinding> {
    let type_only = types
        .iter()
        .filter(|t| !values.iter().any(|v| v.exported == t.exported));
    values
        .iter()
        .chain(type_only)
        .map(|e| ExportBinding {
            exported: e.exported.clone(),
            local: e.local.clone(),
            reexport_file: e.specifier.as_deref().and_then(resolve_spec),
            reexport_specifier: e.specifier.clone(),
        })
        .collect()
}

/// Plain parameters annotated with a type name. Which of those names a pool is the
/// rule's question.
pub(super) fn project_typed_parameters(flow: &ValueFlowFacts) -> Vec<TypedParameter> {
    // A write to a property leaves the name on the same pool.
    let assigned: FxHashSet<(usize, &str)> = flow
        .identifier_writes
        .iter()
        .filter(|write| write.members.is_empty())
        .map(|write| (write.scope, write.name.as_str()))
        .collect();
    flow.parameters
        .iter()
        .filter(|p| p.projection.is_empty())
        .filter_map(|p| {
            let Some(ValueType::Reference(type_name)) = &p.type_reference else {
                return None;
            };
            Some(TypedParameter {
                scope: p.scope,
                name: p.name.clone(),
                type_name: type_name.clone(),
                reassigned: assigned.contains(&(p.scope, p.name.as_str())),
            })
        })
        .collect()
}
