use super::TsFileFacts;
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_resolver::{is_declaration_path, EmitOptions};
use std::path::Path;

impl TsFileFacts {
    /// A require call sharing a specifier with an erased import-equals alias
    /// still loads its module.
    pub(crate) fn import_is_erased(
        &self,
        file: &Path,
        import: &ExtractedImport,
        equals: bool,
        emit: &EmitOptions,
    ) -> bool {
        import.kind == ImportKind::Type
            || is_declaration_path(file)
            || ((equals || import.kind == ImportKind::Static)
                && self.erased_imports.erased(&import.specifier, emit))
    }
}
