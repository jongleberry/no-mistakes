//! What type annotations need: imports and exports that have no value, and typed parameters.

use no_mistakes_core::codebase::dependencies::extract::{
    ExportedBinding, ImportedBinding, ImportedBindingKind, ValueBinding, ValueExpression,
    ValueFlowFacts, ValueType,
};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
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
        .filter(|t| !values.iter().any(|v| v.exported == t.exported))
        .map(|e| (e, true));
    values
        .iter()
        .map(|e| (e, false))
        .chain(type_only)
        .map(|(e, is_type_only)| ExportBinding {
            exported: e.exported.clone(),
            local: e.local.clone(),
            reexport_file: e.specifier.as_deref().and_then(resolve_spec),
            reexport_specifier: e.specifier.clone(),
            is_type_only,
        })
        .collect()
}

/// The names that are assigned again. A write to a property leaves the name on the same
/// value.
pub(super) fn assigned_names(flow: &ValueFlowFacts) -> FxHashSet<(usize, &str)> {
    flow.identifier_writes
        .iter()
        .filter(|write| write.members.is_empty())
        .map(|write| (write.scope, write.name.as_str()))
        .collect()
}

/// Whether the `const` still names one value, also after a write to a property of it.
/// The parts of an object or an array may be other ones then.
pub(super) fn keeps_value(binding: &ValueBinding) -> bool {
    let whole = matches!(
        binding.value,
        ValueExpression::Named { .. }
            | ValueExpression::Member(..)
            | ValueExpression::Call(..)
            | ValueExpression::Awaited(_)
    );
    binding.immutable && (binding.invalidated_at.is_none() || whole)
}

/// Plain parameters annotated with a type name. Which of those names a pool is the
/// rule's question.
pub(super) fn project_typed_parameters(
    flow: &ValueFlowFacts,
    assigned: &FxHashSet<(usize, &str)>,
) -> Vec<TypedParameter> {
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
