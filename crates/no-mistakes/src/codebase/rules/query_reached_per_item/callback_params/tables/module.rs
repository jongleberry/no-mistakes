//! The members of a table that another module of this repository exports.
use super::super::resolve_member::resolve_exported_value;
use super::super::{is_reassigned_local, usable_ts};
use super::import::{import_of, Import};
use super::judge::Origin;
use super::read::{local, Member};
use super::TableScope;
use crate::codebase::dependencies::extract::{ExportedBinding, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;

pub(super) fn imported<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    import: &Import<'a>,
) -> Option<Vec<Member<'a>>> {
    let file = import.file(scope, origin.file)?;
    let Some(export) = import.export.as_deref() else {
        return namespace(scope, origin, file);
    };
    let (origin, name) = exported_binding(scope, origin, file, export)?;
    local(scope, origin, &name, 0)
}

/// Every value export of a module of this repository.
fn namespace<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    file: &'a Path,
) -> Option<Vec<Member<'a>>> {
    let ts = usable_ts(scope.facts, file)?;
    if !ts.star_reexport_specifiers.is_empty()
        || ts
            .exported_bindings
            .iter()
            .any(|export| export.specifier.is_some())
    {
        return None;
    }
    let origin = origin.in_file(scope, file)?;
    Some(
        ts.exported_bindings
            .iter()
            .filter_map(|export| namespace_member(scope, origin, export))
            .collect(),
    )
}

fn namespace_member<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    export: &ExportedBinding,
) -> Option<Member<'a>> {
    let ts = origin.ts;
    let local = export.local.as_str();
    let exported = export.exported.as_str();
    if is_non_value_export(ts, local) {
        return None;
    }
    let has_binding = scope.file_index(origin).binding(0, local).is_some();
    let plain_let = !has_binding
        && ts
            .table_calls
            .known_values
            .get(&0)
            .and_then(|map| map.get(local))
            == Some(&ValueExpression::Scalar(true))
        && ts
            .value_flow
            .identifier_writes
            .iter()
            .filter(|w| w.scope == 0 && w.name == local && w.members.is_empty())
            .count()
            <= 1;
    if plain_let {
        return None;
    }
    let is_value = import_of(origin, local, Some(0)).is_some()
        || ts
            .callable_bindings
            .iter()
            .any(|(s, name, _)| *s == 0 && name == local)
        || is_reassigned_local(ts, local, 0)
        || has_binding;
    if is_value {
        return Some(Member {
            origin,
            key: exported.to_string(),
            value: ValueExpression::Named {
                name: local.to_string(),
                scope: Some(0),
                offset: 0,
                context: None,
            },
        });
    }
    if exported == "default" && local == "default" {
        if let Some((id, _)) = ts
            .callable_scope_ids
            .iter()
            .find(|(_, name)| name == "default")
        {
            return Some(Member {
                origin,
                key: "default".to_string(),
                value: ValueExpression::Callable(*id),
            });
        }
    }
    None
}

/// Types and classes are exports too, and neither is a call here.
fn is_non_value_export(ts: &TsFileFacts, local: &str) -> bool {
    ts.class_scopes
        .binary_search_by(|scope| scope.as_str().cmp(local))
        .is_ok()
        || ts
            .table_calls
            .exported_types
            .binary_search_by(|scope| scope.as_str().cmp(local))
            .is_ok()
}

/// The file that declares an export, and the name it has there.
pub(super) fn exported_binding<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    file: &Path,
    export: &str,
) -> Option<(Origin<'a>, String)> {
    let (file, name) = resolve_exported_value(scope.graph, scope.facts, file, export, 0)?;
    // The index's own path outlives this lookup.
    let (file, _) = scope.index.file_call_indices.get_key_value(&file)?;
    Some((origin.in_file(scope, file)?, name))
}
