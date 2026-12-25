//! The members of a table that another module of this repository exports.
use super::super::resolve_member::resolve_exported_value;
use super::super::usable_ts;
use super::bound::bound_value;
use super::judge::Origin;
use super::named::{exported_name, import_of, imported_file};
use super::read::{local, Member};
use super::TableScope;
use crate::codebase::dependencies::extract::{ImportedBinding, ValueExpression};
use std::path::Path;

pub(super) fn imported<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    import: &ImportedBinding,
) -> Option<Vec<Member<'a>>> {
    let file = imported_file(scope, origin.file, &import.specifier)?;
    let Some(export) = exported_name(import) else {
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
            .filter(|export| {
                // Types and classes are exports too, and neither is a call here.
                import_of(origin, &export.local, Some(0)).is_some()
                    || bound_value(origin, &export.local, 0).is_some()
                    || ts
                        .callable_bindings
                        .iter()
                        .any(|(scope, name, _)| *scope == 0 && *name == export.local)
            })
            .map(|export| Member {
                origin,
                key: export.exported.clone(),
                value: ValueExpression::Named {
                    name: export.local.clone(),
                    scope: Some(0),
                    offset: 0,
                    context: None,
                },
            })
            .collect(),
    )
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
