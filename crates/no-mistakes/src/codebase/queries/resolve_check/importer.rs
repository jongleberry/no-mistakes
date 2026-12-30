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
    /// Whether the import needs no runtime module: it is a type import, its names
    /// are only used as types, or the importing file has no output itself.
    fn is_erased(&self, imp: &ExtractedImport, equals: bool) -> bool {
        self.facts.import_is_erased(self.file, imp, equals, self.emit)
    }
}
