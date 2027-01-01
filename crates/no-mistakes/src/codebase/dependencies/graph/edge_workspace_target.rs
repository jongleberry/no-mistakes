// A legacy main can have a known workspace source even when its generated
// declarations are absent. Preserve only the value load on that compiler miss.
fn additional_workspace_runtime<'a>(
    found: &'a ImportClassification,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    specifier: &str,
    kind: ImportKind,
) -> Option<&'a Path> {
    if found.typescript_workspace_checked() && found.resolver_path().is_none()
        && !matches!(kind, ImportKind::Type | ImportKind::RequireResolve)
    {
        return found.workspace_path().filter(|entry| {
            !is_declaration_path(entry) && workspace.uses_unbuilt_legacy_entry(specifier, entry)
        });
    }
    found.additional_runtime_path(kind)
}

// A runner can retain a package even on a TypeScript miss. On a hit, all
// plans follow both distinct value targets. Type-only loads stay erased.
fn workspace_edge_targets<'a>(
    found: &'a crate::codebase::ts_resolver::ImportClassification,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    imp: &ExtractedImport,
    importer: &Path,
    retain_runtime: bool,
    visible: impl FnOnce(&Path) -> bool,
) -> [Option<&'a Path>; 2] {
    if found.typescript_workspace_checked() {
        if retain_runtime && found.resolver_path().is_none() && imp.kind != ImportKind::Type {
            return [found.workspace_path(), None];
        }
        return [
            found.resolver_path(),
            additional_workspace_runtime(found, workspace, &imp.specifier, imp.kind),
        ];
    }
    let Some(entry) = found.workspace_path() else {
        return [None, None];
    };
    if found.resolver_path().is_some_and(|local| {
        local != entry && resolver.matches_paths_alias(&imp.specifier, importer) && visible(local)
    }) {
        return [None, None];
    }
    [Some(entry), None]
}

fn graph_module_references(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    include_jsdoc: bool,
) -> impl Iterator<Item = &ExtractedImport> {
    let jsdoc = if include_jsdoc {
        facts.jsdoc.imports.as_slice()
    } else {
        &[]
    };
    module_references(facts).chain(jsdoc)
}
