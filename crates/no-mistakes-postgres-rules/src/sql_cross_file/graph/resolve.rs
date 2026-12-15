pub(super) use crate::sql_cross_file::prepared::Facts;
pub(super) use crate::sql_cross_file::prepared::{Edge, Graph, Target};
pub(super) use no_mistakes_ts_facts::extract::{ExportedBinding, ImportedBindingKind};
pub(super) use std::path::{Path, PathBuf};

/// A uniquely resolved local export imported by `importer` under `local`.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct UniqueExport {
    pub producer: PathBuf,
    pub exported: String,
}

pub fn unique_export(
    graph: &dyn Graph,
    facts: &dyn Facts,
    routes: &super::route_index::RegistryRoutes<'_>,
    importer: &Path,
    local: &str,
) -> Option<UniqueExport> {
    let Some(binding) = routes
        .file(importer)
        .and_then(|file| file.imports(routes).get(local))
        .copied()
    else {
        return super::routes::registry_route(graph, routes, importer, local, &[]);
    };
    if binding.kind == ImportedBindingKind::Namespace {
        return None;
    }
    unique_from_imports(graph, facts, importer, &binding.imported)
}

/// A type imported (possibly type-only) under `local`, resolved to the one
/// directly imported module that exports it. Re-exports are not followed.
pub fn unique_type_export(
    graph: &dyn Graph,
    facts: &dyn Facts,
    importer: &Path,
    local: &str,
) -> Option<UniqueExport> {
    let ts = facts.get_ts_facts(importer)?;
    let binding = ts
        .imported_bindings
        .iter()
        .find(|binding| binding.local == local && binding.kind != ImportedBindingKind::Namespace)?;
    let mut producers: Vec<PathBuf> = import_files(graph, importer)
        .into_iter()
        .filter(|target| {
            facts.get_ts_facts(target).is_some_and(|ts| {
                ts.value_flow
                    .type_exports
                    .iter()
                    .any(|export| export.exported == binding.imported)
            })
        })
        .collect();
    producers.sort();
    producers.dedup();
    let [producer] = producers.as_slice() else {
        return None;
    };
    Some(UniqueExport {
        producer: producer.clone(),
        exported: binding.imported.clone(),
    })
}

pub fn unique_namespace_member(
    graph: &dyn Graph,
    facts: &dyn Facts,
    importer: &Path,
    local: &str,
    member: &str,
) -> Option<UniqueExport> {
    let binding = imported(facts, importer, local)?;
    if binding.kind != ImportedBindingKind::Namespace {
        return None;
    }
    unique_from_imports(graph, facts, importer, member)
}

pub(super) fn imported<'a>(
    facts: &'a dyn Facts,
    importer: &Path,
    local: &str,
) -> Option<&'a no_mistakes_ts_facts::extract::ImportedBinding> {
    let ts = facts.get_ts_facts(importer)?;
    if ts.parse_error.is_some() || ts.operational_error.is_some() {
        return None;
    }
    ts.imported_bindings
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == local)
}

fn unique_from_imports(
    graph: &dyn Graph,
    facts: &dyn Facts,
    importer: &Path,
    exported: &str,
) -> Option<UniqueExport> {
    let producers = possible_exports(graph, facts, importer, exported);
    let [producer] = producers.as_slice() else {
        return None;
    };
    Some(UniqueExport {
        producer: producer.producer.clone(),
        exported: producer.exported.clone(),
    })
}

pub fn possible_exports(
    graph: &dyn Graph,
    facts: &dyn Facts,
    importer: &Path,
    exported: &str,
) -> Vec<UniqueExport> {
    let mut producers = Vec::new();
    let mut visited = Vec::new();
    for target in import_files(graph, importer) {
        producers.extend(defining_modules(
            graph,
            facts,
            &target,
            exported,
            &mut visited,
        ));
    }
    producers.sort();
    producers.dedup();
    producers
}

fn import_files(graph: &dyn Graph, importer: &Path) -> Vec<PathBuf> {
    graph
        .dependencies(importer)
        .into_iter()
        .flatten()
        .filter_map(|(target, kind)| match (target, kind) {
            (Target::File(path), Edge::Import | Edge::Require) => Some(path.to_path_buf()),
            _ => None,
        })
        .collect()
}

fn local_export<'a>(bindings: &'a [ExportedBinding], imported: &str) -> Option<&'a str> {
    bindings
        .iter()
        .find(|binding| binding.specifier.is_none() && binding.exported == imported)
        .map(|binding| binding.local.as_str())
}

#[path = "resolve_definitions.rs"]
mod definitions;
use definitions::defining_modules;
