//! `export default <name>` carries the queue that `<name>` holds.
//! `export *` does not re-export `default`, and it does not replace a name
//! the file already exports.

use super::{follow, FileFacts, ImportResolverFacade, Update};
use crate::facts::class_fields::BOUND_DEFAULT;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn default_export_updates<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Vec<Update> {
    let mut updates = Vec::new();
    for (path, file) in facts {
        if file.queue_exports.contains_key("default") {
            continue;
        }
        let Some(alias) = file.default_export_alias.as_deref() else {
            continue;
        };
        let Some(queue_name) = queue_name(facts, resolver, remapper, path, file, alias) else {
            continue;
        };
        for exported in ["default", BOUND_DEFAULT] {
            updates.push(Update::Export {
                file: path.clone(),
                exported: exported.to_string(),
                queue_name: queue_name.clone(),
            });
        }
    }
    updates
}

fn queue_name<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    alias: &str,
) -> Option<String> {
    if let Some(name) = file.queue_bindings.get(alias) {
        return Some(name.clone());
    }
    let lookup = file
        .imported_queue_aliases
        .get(alias)
        .map_or(alias, String::as_str);
    let (specifier, imported) = file.string_imports.get(lookup).cloned().or_else(|| {
        file.imports
            .iter()
            .find(|binding| binding.local == lookup)
            .map(|binding| (binding.source.clone(), binding.imported.clone()))
    })?;
    follow::lookup_export(
        facts,
        resolver,
        remapper,
        path,
        &specifier,
        &imported,
        follow::Want::Queue,
    )
}

/// A star export copies `name` only when this file does not export it.
pub(super) fn export_star_copies(file: &FileFacts, name: &str) -> bool {
    name != "default"
        && name != BOUND_DEFAULT
        && !file.forwarding.namespace_exports.contains_key(name)
        && !file.queue_exports.contains_key(name)
        && !file.export_from.contains_key(name)
        && !file.exported_values.contains(name)
        && file.reexports.iter().all(|(exported, _)| exported != name)
}
