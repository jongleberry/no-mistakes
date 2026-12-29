fn resolve_exported_namespace_reexport_member(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    path: &std::path::Path,
    export: (&CallableFileIndex, &str, &str),
    indexes: &CallableResolutionIndexes,
    visited: &mut ExportResolutionTrace,
) -> ExportedCallableResolution {
    let (file, namespace, member) = export;
    if indexes.value_imports || indexes.external_namespaces {
        let root = resolve_exported_callable(
            edge_inputs,
            facts,
            resolver,
            path,
            namespace,
            indexes,
            visited,
        );
        return match root {
            ExportedCallableResolution::Namespace(target) => resolve_exported_callable(
                edge_inputs,
                facts,
                resolver,
                &target,
                member,
                indexes,
                visited,
            ),
            ExportedCallableResolution::ExternalNamespace(specifier) => {
                ExportedCallableResolution::ExternalModuleExport(specifier, member.to_string())
            }
            ExportedCallableResolution::Ambiguous(_)
            | ExportedCallableResolution::Unknown => ExportedCallableResolution::Unknown,
            _ if file.exported.contains_key(namespace) => ExportedCallableResolution::Absent,
            _ => resolve_star_export(
                edge_inputs,
                facts,
                resolver,
                (path, &format!("{namespace}.{member}"), file),
                indexes,
                visited,
            ),
        };
    }
    if member.contains('.') {
        return ExportedCallableResolution::Absent;
    }
    let mut ns_visited = FxHashSet::default();
    let lookup = NamespaceResolveEnv {
        edge_inputs,
        facts,
        resolver,
        indexes,
    };
    match resolve_namespace_source(&lookup, path, namespace, visited, &mut ns_visited) {
        NamespaceSource::Namespace(target_path) => resolve_exported_callable(
            edge_inputs,
            facts,
            resolver,
            &target_path,
            member,
            indexes,
            visited,
        ),
        NamespaceSource::ExternalNamespace(specifier) => {
            ExportedCallableResolution::ExternalModuleExport(specifier, member.to_string())
        }
        NamespaceSource::Unknown => ExportedCallableResolution::Unknown,
        NamespaceSource::Absent | NamespaceSource::NonNamespace(..) => {
            ExportedCallableResolution::Absent
        }
    }
}

fn resolve_exported_namespace_import(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    path: &std::path::Path,
    alias: (&CallableFileIndex, &str),
    indexes: &CallableResolutionIndexes,
    visited: &mut ExportResolutionTrace,
) -> Option<ExportedCallableResolution> {
    if !indexes.value_imports && !indexes.external_namespaces {
        return None;
    }
    let binding = alias.0.imported.get(alias.1).filter(|binding| {
        binding.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
    })?;
    Some(
        match resolve_indexed_import(resolver, path, binding)
            .and_then(|target| inputs.graph_files.visible_path(&target))
        {
            Some(target) => {
                visited.record_source(facts, target, true);
                ExportedCallableResolution::Namespace(target.to_path_buf())
            }
            None if indexes.external_namespaces && external_module_specifier(&binding.specifier) => {
                ExportedCallableResolution::ExternalNamespace(binding.specifier.clone())
            }
            None => ExportedCallableResolution::Unknown,
        },
    )
}

fn resolve_exported_namespace_member_alias(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    path: &std::path::Path,
    alias: (&CallableFileIndex, &str),
    indexes: &CallableResolutionIndexes,
    visited: &mut ExportResolutionTrace,
) -> Option<ExportedCallableResolution> {
    let (file, local) = alias;
    let (namespace, export) = local.split_once('.')?;
    if export.contains('.') {
        return None;
    }
    let imported = file.imported.get(namespace).filter(|imported| {
        imported.kind == crate::codebase::dependencies::extract::ImportedBindingKind::Namespace
    })?;
    let visible_target = resolve_indexed_import(resolver, path, imported)
        .and_then(|target_path| edge_inputs.graph_files.visible_path(&target_path));
    if let Some(target_path) = visible_target {
        return Some(resolve_exported_callable(
            edge_inputs,
            facts,
            resolver,
            target_path,
            export,
            indexes,
            visited,
        ));
    }
    Some(if external_module_specifier(&imported.specifier) {
        ExportedCallableResolution::ExternalModuleExport(
            imported.specifier.clone(),
            export.to_string(),
        )
    } else {
        ExportedCallableResolution::Unknown
    })
}

fn exported_local_callable(
    file: &CallableFileIndex,
    path: &std::path::Path,
    local: String,
    resolved: Option<&ResolvedLocalCallee>,
) -> ExportedCallableResolution {
    let callable_id = resolved
        .and_then(|resolved| resolved.callable_id)
        .or_else(|| file.resolve_local_callable_id(Some(0), &local));
    ExportedCallableResolution::Callable(path.to_path_buf(), local, callable_id)
}

include!("export_resolution_namespace_stars.rs");
