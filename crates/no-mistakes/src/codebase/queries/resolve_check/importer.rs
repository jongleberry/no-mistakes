/// The file whose imports are classified.
#[derive(Clone, Copy)]
pub(super) struct Importer<'a> {
    pub(super) file: &'a Path,
    pub(super) root: &'a Path,
    pub(super) emit: &'a crate::codebase::ts_resolver::EmitOptions,
    pub(super) facts: &'a TsFileFacts,
    pub(super) sources: &'a SourceStore,
}

impl Importer<'_> {
    /// Whether the import needs no runtime module: it is a type import, its names
    /// are only used as types, or the importing file has no output itself.
    fn is_erased(&self, imp: &ExtractedImport, equals: bool) -> bool {
        imp.kind == ImportKind::Type
            || is_declaration_file(self.file)
            || ((equals || imp.kind == ImportKind::Static)
                && self.facts.erased_imports.erased(&imp.specifier, self.emit))
    }
}
