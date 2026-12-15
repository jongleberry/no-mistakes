use no_mistakes_ts_facts::extract::{ExportedBinding, ExtractedImport, ImportedBinding};
impl super::modules::ModuleFacts for crate::codebase::ts_source::facts::TsFileFacts {
    fn imported_bindings(&self) -> &[ImportedBinding] {
        &self.imported_bindings
    }
    fn exported_bindings(&self) -> &[ExportedBinding] {
        &self.exported_bindings
    }
    fn imports(&self) -> &[ExtractedImport] {
        &self.imports
    }
    fn eager_require_specifiers(&self) -> &[String] {
        &self.eager_require_specifiers
    }
    fn star_reexport_specifiers(&self) -> &[String] {
        &self.star_reexport_specifiers
    }
}
