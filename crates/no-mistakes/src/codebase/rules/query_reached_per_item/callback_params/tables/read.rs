//! The members of a table, or `None` when some of them cannot be listed.
use super::super::resolve_member::{has_receiver_mutation, resolve_exported_value};
use super::super::{is_reassigned_local, usable_ts};
use super::bound::{bound_value, frozen_object, grows};
use super::judge::Origin;
use super::named::{import_of, imported_file};
use super::TableScope;
use crate::codebase::dependencies::extract::{ImportedBindingKind, ValueExpression};
use std::path::PathBuf;

/// The key of a member whose own key is computed.
pub(super) const ANY_KEY: &str = "*";

pub(super) struct Member<'a> {
    pub origin: Origin<'a>,
    pub key: String,
    pub value: ValueExpression,
}

pub(super) fn members<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    table: &ValueExpression,
) -> Option<Vec<Member<'a>>> {
    let origin = origin.deeper()?;
    match table {
        ValueExpression::Object(fields, _) => {
            // An inherited member is not listed.
            (!fields.contains_key("__proto__")).then(|| listed(origin, fields.iter()))
        }
        ValueExpression::Array(fields) => Some(listed(origin, fields.iter())),
        ValueExpression::OpenObject(fields, spreads, computed) => {
            if fields.contains_key("__proto__") {
                return None;
            }
            let mut found = listed(origin, fields.iter());
            for spread in spreads.iter() {
                found.extend(members(scope, origin, spread)?);
            }
            found.extend(computed.iter().map(|value| Member {
                origin,
                key: ANY_KEY.to_string(),
                value: value.clone(),
            }));
            Some(found)
        }
        ValueExpression::Member(base, key) => {
            let mut found = Vec::new();
            let mut known = false;
            for member in members(scope, origin, base)? {
                if member.key == *key || member.key == ANY_KEY {
                    known = true;
                    found.extend(members(scope, member.origin, &member.value)?);
                }
            }
            known.then_some(found)
        }
        ValueExpression::OpaqueMember(base) => {
            let mut found = Vec::new();
            for member in members(scope, origin, base)? {
                found.extend(members(scope, member.origin, &member.value)?);
            }
            Some(found)
        }
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            let mut found = members(scope, origin, left)?;
            found.extend(members(scope, origin, right)?);
            Some(found)
        }
        ValueExpression::Null | ValueExpression::Undefined => Some(Vec::new()),
        ValueExpression::Call(start, end) => {
            members(scope, origin, frozen_object(origin, *start, *end)?)
        }
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => match import_of(origin, name, *binding) {
            Some(import) => {
                if has_receiver_mutation(origin.ts, name, Some(0)) {
                    return None;
                }
                let file = imported_file(scope, origin.file, &import.specifier)?;
                match import.kind {
                    ImportedBindingKind::Named => exported(scope, origin, file, &import.imported),
                    ImportedBindingKind::Default => exported(scope, origin, file, "default"),
                    ImportedBindingKind::Namespace => namespace(scope, origin, file),
                }
            }
            None => local(scope, origin, name, (*binding)?),
        },
        _ => None,
    }
}

fn listed<'a, 'v>(
    origin: Origin<'a>,
    fields: impl Iterator<Item = (&'v String, &'v ValueExpression)>,
) -> Vec<Member<'a>> {
    fields
        .map(|(key, value)| Member {
            origin,
            key: key.clone(),
            value: value.clone(),
        })
        .collect()
}

fn local<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<Vec<Member<'a>>> {
    let changed_elsewhere = binding == 0
        && scope
            .index
            .mutated_exported_objects
            .contains(&(origin.file.to_path_buf(), name.to_string()));
    if changed_elsewhere
        || is_reassigned_local(origin.ts, name, binding)
        || has_receiver_mutation(origin.ts, name, Some(binding))
        || grows(origin, name, binding)
    {
        return None;
    }
    members(scope, origin, bound_value(origin, name, binding)?)
}

fn exported<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    file: &'a std::path::Path,
    export: &str,
) -> Option<Vec<Member<'a>>> {
    let (file, name) = resolve_exported_value(scope.graph, scope.facts, file, export, 0)?;
    let origin = known_file(scope, origin, file)?;
    local(scope, origin, &name, 0)
}

/// Every value export of a module of this repository.
fn namespace<'a>(
    scope: &TableScope<'a>,
    origin: Origin<'a>,
    file: &'a std::path::Path,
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

/// The index's own path for `file`, which outlives this lookup.
fn known_file<'a>(scope: &TableScope<'a>, origin: Origin<'a>, file: PathBuf) -> Option<Origin<'a>> {
    let (file, _) = scope.index.file_call_indices.get_key_value(&file)?;
    origin.in_file(scope, file)
}
