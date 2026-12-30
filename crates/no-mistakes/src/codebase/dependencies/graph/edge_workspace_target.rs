// A runner can retain a package even on a TypeScript miss. On a hit, all
// plans follow both distinct value targets. Type-only loads stay erased.
fn workspace_edge_targets<'a>(
    found: &'a crate::codebase::ts_resolver::ImportClassification,
    resolver: &dyn ImportResolution,
    imp: &ExtractedImport,
    importer: &Path,
    retain_runtime: bool,
    visible: impl FnOnce(&Path) -> bool,
) -> [Option<&'a Path>; 2] {
    if found.typescript_workspace_checked() {
        let primary = found.resolver_path().or_else(|| {
            (retain_runtime && imp.kind != ImportKind::Type)
                .then(|| found.workspace_path())
                .flatten()
        });
        return [primary, found.additional_runtime_path(imp.kind)];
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
