//! Fills a hole that names an exported immutable string constant or const record entry.

use super::program::{Filled, Shared};
use crate::codebase::dependencies::extract::ImportedBindingKind;
use crate::codebase::postgres::embedded::helpers::{
    inserted::imported, split::with_origin_entry, ImportedRecordEscape, ImportedSite,
};
use crate::codebase::postgres::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::codebase::postgres::EmbeddedSqlOptions;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct RecordPoison {
    records: FxHashSet<(PathBuf, String)>,
    modules: FxHashSet<PathBuf>,
}

impl RecordPoison {
    pub(super) fn contains(&self, origin: &Path, local: &str) -> bool {
        self.modules.contains(origin)
            || self
                .records
                .contains(&(origin.to_path_buf(), local.to_owned()))
    }
}

/// Resolves every recorded imported-record escape or write to its declaring
/// `(origin, local)` so a write or object escape through any alias, namespace,
/// or re-export poisons every lookup of that same record.
pub(super) fn collect_poisoned_records<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
) {
    let escapes: Vec<(PathBuf, usize, ImportedRecordEscape)> = shared
        .files
        .iter()
        .flat_map(|(path, file)| {
            file.postgres().embedded_sql.iter().enumerate().flat_map(
                move |(profile, (_, embedded))| {
                    embedded
                        .imported_record_escapes
                        .iter()
                        .cloned()
                        .map(move |escape| (path.clone(), profile, escape))
                },
            )
        })
        .collect();
    if escapes.is_empty() {
        return;
    }
    for (from, profile, escape) in escapes {
        if escape.member.is_none() && is_namespace_import(shared, &from, &escape.local) {
            poison_namespace_module(shared, &from, &escape.local);
            continue;
        }
        let Some((origin, local)) = shared.find(&from, &escape.local, escape.member.as_deref())
        else {
            continue;
        };
        if origin == from {
            continue;
        }
        let Some(path) = &escape.path else {
            shared.record_poison.records.insert((origin, local));
            continue;
        };
        let is_string_leaf = shared
            .files
            .get(&origin)
            .and_then(|file| file.postgres().embedded_sql.get(profile))
            .and_then(|(_, embedded)| embedded.exported_const_records.get(&local))
            .is_some_and(|record| record.lookup_path(path).is_some());
        if !is_string_leaf {
            shared.record_poison.records.insert((origin, local));
        }
    }
}

fn is_namespace_import<R>(shared: &Shared<'_, R>, from: &Path, local: &str) -> bool {
    shared.files.get(from).is_some_and(|file| {
        file.ts.imported_bindings.iter().any(|binding| {
            binding.local == local
                && !binding.is_type_only
                && binding.kind == ImportedBindingKind::Namespace
        })
    })
}

fn poison_namespace_module<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    from: &Path,
    local: &str,
) {
    let Some(specifier) = shared.files.get(from).and_then(|file| {
        file.ts.imported_bindings.iter().find_map(|binding| {
            (binding.local == local
                && !binding.is_type_only
                && binding.kind == ImportedBindingKind::Namespace)
                .then(|| binding.specifier.clone())
        })
    }) else {
        return;
    };
    let Some(target) = shared.locator.target(&specifier, from) else {
        return;
    };
    let mut stack = vec![target];
    while let Some(module) = stack.pop() {
        if !shared.record_poison.modules.insert(module.clone()) {
            continue;
        }
        let Some(file) = shared.files.get(&module) else {
            continue;
        };
        let forwards: Vec<String> = file
            .ts
            .exported_bindings
            .iter()
            .filter_map(|b| b.specifier.clone())
            .chain(file.ts.star_reexport_specifiers.iter().cloned())
            .collect();
        for next_spec in forwards {
            if let Some(next) = shared.locator.target(&next_spec, &module) {
                stack.push(next);
            }
        }
    }
}

pub(super) fn const_record<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<Filled> {
    let (origin, local) = shared.find(from, &site.local, site.member.as_deref())?;
    if origin == from || shared.record_poison.contains(&origin, &local) {
        return None;
    }
    let (_, embedded) = shared
        .files
        .get(&origin)?
        .postgres()
        .embedded_sql
        .iter()
        .find(|(known, _)| known == options)?;
    let record = embedded.exported_const_records.get(&local)?;
    let text = record.lookup(&site.args)?;
    let sql = RecoveredSql {
        origins: vec![0; text.len()],
        sql: text.to_owned(),
        line: record.line,
        positions: Vec::new(),
        invocations: Default::default(),
    };
    let sql = with_origin_entry(sql).with_source_file(&origin);
    Some(Filled {
        texts: vec![sql],
        contributes_sql: true,
        replaces_base: false,
    })
}

pub(super) fn recovered<R: FnMut(&str, &Path) -> Option<PathBuf>>(
    shared: &mut Shared<'_, R>,
    options: &EmbeddedSqlOptions,
    from: &Path,
    site: &ImportedSite,
) -> Option<RecoveredSql> {
    let (origin, local) = shared.find(from, &site.local, site.member.as_deref())?;
    // The name was not an import of another module. A same-file const is
    // inlined during the walk, so this hole has nothing to fill.
    if origin == from {
        return None;
    }
    let (_, embedded) = shared
        .files
        .get(&origin)?
        .postgres()
        .embedded_sql
        .iter()
        .find(|(known, _)| known == options)?;
    let constant = embedded.exported_constants.get(&local)?;
    // A const export fixes the binding, not the builder object's contents.
    // Another importer can mutate it after this per-file export snapshot.
    if constant.fragment {
        return None;
    }
    let sql = constant.sql.clone();
    // Preserve legacy named-import locations for profiles without exact origin demand.
    Some(if site.member.is_some() || options.exact_constant_origins {
        with_origin_entry(sql).with_source_file(&origin)
    } else {
        imported(sql, &origin, site.line)
    })
}
