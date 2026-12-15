#[derive(Clone, PartialEq, Eq)]
enum NamespaceSource {
    Absent,
    NonNamespace(std::path::PathBuf, String),
    Namespace(std::path::PathBuf),
    ExternalNamespace(String),
    Unknown,
}

struct NamespaceResolveEnv<'a> {
    edge_inputs: &'a GraphEdgeBuildInputs<'a>,
    facts: &'a dyn TsFactLookup,
    resolver: &'a dyn ImportResolution,
    indexes: &'a CallableResolutionIndexes,
}

fn resolve_namespace_source(
    lookup: &NamespaceResolveEnv<'_>,
    path: &std::path::Path,
    namespace: &str,
    visited: &mut ExportResolutionTrace,
    ns_visited: &mut FxHashSet<(std::path::PathBuf, String)>,
) -> NamespaceSource {
    if !ns_visited.insert((path.to_path_buf(), namespace.to_string())) {
        return NamespaceSource::Absent;
    }
    visited.record_source(lookup.facts, path, lookup.indexes.value_imports);
    let Some(file) = lookup.indexes.file(lookup.facts, path) else {
        return NamespaceSource::Unknown;
    };
    if let Some(binding) = file.exported.get(namespace) {
        return resolve_bound_namespace_source(lookup, path, &file, binding, visited, ns_visited);
    }
    if namespace == "default" {
        return NamespaceSource::Absent;
    }
    let mut found = Vec::new();
    let mut has_unknown = false;
    for specifier in &file.stars {
        let Some(target) = lookup
            .resolver
            .resolve(specifier, path)
            .and_then(|target_path| lookup.edge_inputs.graph_files.visible_path(&target_path))
        else {
            has_unknown = true;
            continue;
        };
        let mut branch_visited = ns_visited.clone();
        match resolve_namespace_source(lookup, target, namespace, visited, &mut branch_visited) {
            NamespaceSource::Absent => {}
            NamespaceSource::Unknown => has_unknown = true,
            other => {
                if !found.contains(&other) {
                    found.push(other);
                }
            }
        }
    }
    if has_unknown || found.len() > 1 {
        NamespaceSource::Unknown
    } else {
        found.pop().unwrap_or(NamespaceSource::Absent)
    }
}

fn resolve_bound_namespace_source(
    lookup: &NamespaceResolveEnv<'_>,
    path: &std::path::Path,
    file: &CallableFileIndex,
    binding: &crate::codebase::dependencies::extract::ExportedBinding,
    visited: &mut ExportResolutionTrace,
    ns_visited: &mut FxHashSet<(std::path::PathBuf, String)>,
) -> NamespaceSource {
    if let Some(specifier) = &binding.specifier {
        let Some(target) = lookup
            .resolver
            .resolve(specifier, path)
            .and_then(|target_path| lookup.edge_inputs.graph_files.visible_path(&target_path))
        else {
            return if binding.local == "*" && external_module_specifier(specifier) {
                NamespaceSource::ExternalNamespace(specifier.clone())
            } else {
                NamespaceSource::Unknown
            };
        };
        if binding.local == "*" {
            return NamespaceSource::Namespace(target.to_path_buf());
        }
        return resolve_namespace_source(lookup, target, &binding.local, visited, ns_visited);
    }
    if let Some(imported) = file.imported.get(&binding.local) {
        let Some(target) = resolve_indexed_import(lookup.resolver, path, imported)
            .and_then(|target_path| lookup.edge_inputs.graph_files.visible_path(&target_path))
        else {
            return if imported.kind
                == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
                && external_module_specifier(&imported.specifier)
            {
                NamespaceSource::ExternalNamespace(imported.specifier.clone())
            } else {
                NamespaceSource::Unknown
            };
        };
        if imported.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace {
            return NamespaceSource::Namespace(target.to_path_buf());
        }
        return resolve_namespace_source(
            lookup,
            target,
            &imported.imported,
            visited,
            ns_visited,
        );
    }
    NamespaceSource::NonNamespace(path.to_path_buf(), binding.local.clone())
}
