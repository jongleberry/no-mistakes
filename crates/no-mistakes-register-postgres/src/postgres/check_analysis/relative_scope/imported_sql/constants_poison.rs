//! Resolving imported-record escapes and writes, so a write or object escape
//! through any alias, namespace, or re-export poisons every lookup of that record.

use super::super::program::Shared;
use crate::postgres::embedded::helpers::ImportedRecordEscape;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct RecordPoison {
    records: FxHashSet<(PathBuf, String)>,
    modules: FxHashSet<PathBuf>,
}

impl RecordPoison {
    pub fn contains(&self, origin: &Path, local: &str) -> bool {
        self.modules.contains(origin)
            || self
                .records
                .contains(&(origin.to_path_buf(), local.to_owned()))
    }
}

/// Resolves every recorded imported-record escape or write to its declaring
/// `(origin, local)` so a write or object escape through any alias, namespace,
/// or re-export poisons every lookup of that same record.
pub fn collect_poisoned_records<R: FnMut(&str, &Path) -> Option<PathBuf>>(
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
