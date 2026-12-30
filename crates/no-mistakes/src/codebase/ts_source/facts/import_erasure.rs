use super::TsFileFacts;
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::ts_resolver::{is_declaration_path, EmitOptions};
use std::path::Path;

impl TsFileFacts {
    /// Import-equals follows ordinary imports in the module reference stream.
    /// Only JavaScript's built-in require is a compiler reference at a call site.
    pub(crate) fn compiler_reference(&self, file: &Path, kind: ImportKind, index: usize) -> bool {
        match kind {
            ImportKind::RequireResolve => false,
            ImportKind::Require => {
                index >= self.imports.len()
                    || (!self.is_loader_read(index)
                        && matches!(
                            file.extension().and_then(|ext| ext.to_str()),
                            Some("js" | "jsx" | "mjs" | "cjs")
                        ))
            }
            _ => true,
        }
    }

    pub(crate) fn has_compiler_reference(
        &self,
        file: &Path,
        source: &str,
        kind: ImportKind,
    ) -> bool {
        kind != ImportKind::Require
            || self
                .imports
                .iter()
                .chain(&self.namespaces.import_equals)
                .enumerate()
                .any(|(index, import)| {
                    import.specifier == source
                        && import.kind == kind
                        && self.compiler_reference(file, kind, index)
                })
    }

    /// module_references chains import-equals after ordinary imports.
    pub(crate) fn module_reference_is_erased(
        &self,
        file: &Path,
        import: &ExtractedImport,
        index: usize,
        emit: &EmitOptions,
    ) -> bool {
        let equals = index
            .checked_sub(self.imports.len())
            .filter(|&i| i < self.namespaces.import_equals.len());
        equals.is_some_and(|i| self.namespaces.ambient_import_equals.contains(&i))
            || self.import_is_erased(file, import, equals.is_some(), emit)
    }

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
