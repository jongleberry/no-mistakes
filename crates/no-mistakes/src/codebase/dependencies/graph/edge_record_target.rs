fn record_import_target_path<'a>(
    target_path: Option<&'a Path>,
    classification: &'a crate::codebase::ts_resolver::ImportClassification,
    imp: &ExtractedImport,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    if classification.typescript_workspace_checked()
        && matches!(imp.kind, ImportKind::Static | ImportKind::Type)
    {
        return classification
            .resolver_path()
            .and_then(|target| graph_files.visible_path(target));
    }
    target_path
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RuntimePreference {
    Resolved,
    DeclarationAlias,
    Package,
}

impl RuntimePreference {
    fn for_import(found: &crate::codebase::ts_resolver::ImportClassification) -> Self {
        if found.typescript_workspace_checked() {
            Self::Package
        } else if found.prefers_workspace_runtime() {
            Self::DeclarationAlias
        } else {
            Self::Resolved
        }
    }
}
