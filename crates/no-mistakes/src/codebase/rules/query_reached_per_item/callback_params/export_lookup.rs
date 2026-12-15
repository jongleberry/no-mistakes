use super::super::{CheckFactMap, DepGraph};
use super::resolve_member::static_import_file;
use super::usable_ts;
use crate::codebase::dependencies::extract::ImportedBindingKind;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ExportLookup {
    Missing,
    Ambiguous,
    Target(PathBuf, String),
    Namespace(PathBuf),
}

pub(super) fn lookup_exported_binding(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file: &Path,
    export_name: &str,
    depth: u8,
) -> ExportLookup {
    let mut visited = FxHashSet::default();
    lookup_exported_binding_inner(graph, facts, file, export_name, depth, &mut visited)
}

fn lookup_exported_binding_inner(
    graph: &DepGraph,
    facts: &CheckFactMap,
    file: &Path,
    export_name: &str,
    depth: u8,
    visited: &mut FxHashSet<(PathBuf, String)>,
) -> ExportLookup {
    if !visited.insert((file.to_path_buf(), export_name.to_string())) {
        return ExportLookup::Missing;
    }
    if depth >= 4 {
        return ExportLookup::Ambiguous;
    }
    let Some(ts) = usable_ts(facts, file) else {
        return ExportLookup::Ambiguous;
    };
    if let Some(binding) = ts
        .exported_bindings
        .iter()
        .find(|b| b.exported == export_name)
    {
        if let Some(spec) = &binding.specifier {
            let Some(next) = static_import_file(graph, file, spec) else {
                return ExportLookup::Ambiguous;
            };
            if binding.local == "*" {
                return ExportLookup::Namespace(next.to_path_buf());
            }
            return lookup_exported_binding_inner(
                graph,
                facts,
                next,
                &binding.local,
                depth + 1,
                visited,
            );
        }
        if let Some(imp) = ts
            .imported_bindings
            .iter()
            .find(|imp| !imp.is_type_only && imp.local == binding.local)
        {
            let Some(next) = static_import_file(graph, file, &imp.specifier) else {
                return ExportLookup::Ambiguous;
            };
            return match imp.kind {
                ImportedBindingKind::Namespace => ExportLookup::Namespace(next.to_path_buf()),
                ImportedBindingKind::Named => lookup_exported_binding_inner(
                    graph,
                    facts,
                    next,
                    &imp.imported,
                    depth + 1,
                    visited,
                ),
                ImportedBindingKind::Default => {
                    lookup_exported_binding_inner(graph, facts, next, "default", depth + 1, visited)
                }
            };
        }
        return ExportLookup::Target(file.to_path_buf(), binding.local.clone());
    }
    if export_name == "default" {
        return ExportLookup::Missing;
    }
    let mut found = None;
    for spec in &ts.star_reexport_specifiers {
        let Some(next) = static_import_file(graph, file, spec) else {
            return ExportLookup::Ambiguous;
        };
        let mut branch_visited = visited.clone();
        match lookup_exported_binding_inner(
            graph,
            facts,
            next,
            export_name,
            depth + 1,
            &mut branch_visited,
        ) {
            ExportLookup::Missing => continue,
            ExportLookup::Ambiguous => return ExportLookup::Ambiguous,
            candidate => {
                if found.as_ref().is_some_and(|prev| prev != &candidate) {
                    return ExportLookup::Ambiguous;
                }
                found = Some(candidate);
            }
        }
    }
    found.unwrap_or(ExportLookup::Missing)
}

#[cfg(test)]
#[path = "export_lookup_tests.rs"]
mod tests;
