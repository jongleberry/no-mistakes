use crate::import_shape::is_runtime_import;
use crate::imports::resolve_import;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) struct ImportEntry {
    pub(crate) resolved_path: PathBuf,
    pub(crate) exported_name: String,
}

pub(crate) type ImportTable = HashMap<String, ImportEntry>;

/// A file's imports, split by whether the relative lookup found their file.
#[derive(Default)]
pub(crate) struct ImportTables {
    pub(crate) resolved: ImportTable,
    /// Imports that need a tsconfig alias or a workspace package: local name
    /// to `(import specifier, exported name)`.
    pub(crate) unresolved: HashMap<String, (String, String)>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(crate) fn build_import_table(abs_path: &Path, program: &Program<'_>) -> ImportTable {
    build_import_tables(abs_path, program, None).resolved
}

pub(crate) fn build_import_table_from_visible(
    abs_path: &Path,
    program: &Program<'_>,
    visible_files: &crate::fx::PathSet,
) -> ImportTable {
    build_import_tables(abs_path, program, Some(visible_files)).resolved
}

pub(crate) fn build_import_tables(
    abs_path: &Path,
    program: &Program<'_>,
    visible_files: Option<&crate::fx::PathSet>,
) -> ImportTables {
    let mut tables = ImportTables::default();
    for stmt in &program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if !is_runtime_import(import) {
            continue;
        }
        let source = crate::ast::js_literal(&import.source);
        let resolved = match visible_files {
            Some(visible) => crate::fetch::resolve::resolve_import_from_visible(
                abs_path,
                source.as_ref(),
                visible,
            ),
            None => resolve_import(abs_path, source.as_ref()),
        };
        for specifier in import.specifiers.iter().flatten() {
            let (local, exported_name) = match specifier {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    (&s.local, "default".to_string())
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    (&s.local, "*".to_string())
                }
                ImportDeclarationSpecifier::ImportSpecifier(s) => (
                    &s.local,
                    crate::ast::module_export_name(&s.imported).into_owned(),
                ),
            };
            let local = local.name.to_string();
            if let Some(resolved_path) = resolved.clone() {
                let entry = ImportEntry {
                    resolved_path,
                    exported_name,
                };
                tables.resolved.insert(local, entry);
            } else {
                let entry = (source.to_string(), exported_name);
                tables.unresolved.insert(local, entry);
            }
        }
    }
    tables
}
