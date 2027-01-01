//! Asks the file that exports a name whether its value can be SQL.
//!
//! Anything that cannot be looked up can be SQL.

use super::super::program::Shared;
use crate::postgres::embedded::walk::inventory_helpers::{
    InventoryEffect, NameRef, SqlNames, SqlSummary,
};
use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// A library call inside a helper may pass only imported names.
pub(super) fn is_collection(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    from: &Path,
    options: &EmbeddedSqlOptions,
    name: &str,
) -> bool {
    let Some((origin, local)) = shared.find(from, name, None) else {
        return false;
    };
    shared.files.get(&origin).is_some_and(|file| {
        file.ts.parse_error.is_none()
            && file.ts.operational_error.is_none()
            && file
                .postgres()
                .embedded_sql
                .iter()
                .find(|(profile, _)| profile.as_ref() == options)
                .is_some_and(|(_, embedded)| {
                    embedded.inventory_helpers.collections.contains(&local)
                })
    })
}

pub(super) fn passes_sql(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    from: &Path,
    options: &EmbeddedSqlOptions,
    effect: &InventoryEffect,
) -> bool {
    let InventoryEffect::UnreadUse { imports, .. } = effect else {
        return true;
    };
    imports.is_empty()
        || can_be_sql(
            shared,
            from,
            options,
            &SqlSummary {
                possible: false,
                names: imports.iter().cloned().collect(),
            },
        )
}

pub(super) fn can_be_sql(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    from: &Path,
    options: &EmbeddedSqlOptions,
    passed: &SqlSummary,
) -> bool {
    if passed.possible {
        return true;
    }
    let mut pending: Vec<(PathBuf, NameRef)> = passed
        .names
        .iter()
        .map(|name| (from.to_path_buf(), name.clone()))
        .collect();
    let mut seen = FxHashSet::default();
    while let Some((file, (local, member))) = pending.pop() {
        let Some((origin, name, namespace)) =
            exporter(shared, options, &file, &local, member.as_deref())
        else {
            return true;
        };
        // The member of a namespace names the export, so what else was read of
        // it is unknown.
        let property = if namespace {
            Some(String::new())
        } else {
            member
        };
        if !seen.insert((origin.clone(), name.clone(), property.clone())) {
            continue;
        }
        let Some(names) = sql_names(shared, &origin, options) else {
            return true;
        };
        // An exported name the file never binds cannot be judged.
        if !names.summaries.contains_key(&name) && !names.imports.contains(&name) {
            return true;
        }
        let start = SqlSummary {
            possible: false,
            names: [(name, property)].into_iter().collect(),
        };
        let open = names.open(&start, |_| false);
        if open.possible {
            return true;
        }
        pending.extend(open.names.into_iter().map(|next| (origin.clone(), next)));
    }
    false
}

fn sql_names<'a>(
    shared: &Shared<'a, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    file: &Path,
    options: &EmbeddedSqlOptions,
) -> Option<&'a SqlNames> {
    let facts = shared.files.get(file)?;
    let parsed = facts.ts.parse_error.is_none() && facts.ts.operational_error.is_none();
    let (_, embedded) = facts
        .postgres()
        .embedded_sql
        .iter()
        .find(|(profile, _)| parsed && profile.as_ref() == options)?;
    Some(&embedded.inventory_helpers.sql_names)
}

/// The file and local name behind a name `from` imports.
fn exporter(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    local: &str,
    member: Option<&str>,
) -> Option<(PathBuf, String, bool)> {
    let import = shared
        .files
        .get(from)?
        .ts
        .imported_bindings
        .iter()
        .find(|binding| binding.local == local && !binding.is_type_only)?;
    // A property of an imported object is judged by the object.
    let namespace = import.kind == ImportedBindingKind::Namespace;
    let member = member.filter(|_| namespace);
    if let Some((origin, name)) = shared.find(from, local, member) {
        return Some((origin, name, namespace));
    }
    let name = member.unwrap_or(&import.imported);
    let target = shared.locator.target(&import.specifier, from)?;
    sql_names(shared, &target, options)?
        .exported_enums
        .contains(name)
        .then(|| (target, name.to_string(), namespace))
}
