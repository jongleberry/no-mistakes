/// Declaration files only satisfy an import that is erased, because they do not
/// emit a runtime module.
pub(super) fn is_declaration_file(path: &Path) -> bool {
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.ends_with(b".d.ts") || bytes.ends_with(b".d.mts") || bytes.ends_with(b".d.cts")
}

/// The file whose imports are classified.
#[derive(Clone, Copy)]
pub(super) struct Importer<'a> {
    pub(super) file: &'a Path,
    pub(super) root: &'a Path,
    pub(super) emit: &'a crate::codebase::ts_resolver::EmitOptions,
    pub(super) role_emit: &'a crate::codebase::ts_resolver::EmitOptions,
    pub(super) facts: &'a TsFileFacts,
    pub(super) sources: &'a SourceStore,
}

impl Importer<'_> {
    fn ambiguous_export(&self, imp: &ExtractedImport, erased: bool, ambient: bool) -> bool {
        erased
            && !ambient
            && imp.kind != ImportKind::Type
            && !is_declaration_file(self.file)
            && self.facts.erased_imports.exported_alias(&imp.specifier)
    }

    /// Whether the import needs no runtime module: it is a type import, its names
    /// are only used as types, or the importing file has no output itself.
    fn is_erased(&self, imp: &ExtractedImport, equals: bool) -> bool {
        self.facts.import_is_erased(self.file, imp, equals, self.emit)
    }
}

/// Select the existing resolved path independently of the optional role labels.
fn selected_target(
    classification: &crate::codebase::ts_resolver::ImportClassification,
    kind: ImportKind,
    erased: bool,
) -> Option<&Path> {
    // An alias with a file comes before a workspace package of the same name.
    // Workspace targets use the graph's visible projection.
    let answers = |path: &&Path| !is_declaration_file(path) || erased;
    // A declaration file answers only an erased import, so a value load whose
    // TypeScript target is a declaration still needs the runtime entry that
    // carries the implementation. The fallback cannot leak a mode-inconsistent
    // answer: it fires only when TypeScript resolution did select the package.
    let typescript_owned = erased || matches!(kind, ImportKind::Static | ImportKind::Type);
    let selected = classification.resolver_path();
    let runtime = classification.workspace_path().filter(answers);
    if !classification.typescript_workspace_checked() {
        selected.filter(answers).or(runtime)
    } else if typescript_owned {
        selected.and_then(|path| Some(path).filter(answers).or(runtime))
    } else {
        runtime
    }
}
