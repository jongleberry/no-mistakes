//! The import bindings of one file, keyed by local name. The specifiers stay
//! unresolved: the request resolves them with `codebase::import_lookup`.

use crate::import_shape::is_runtime_import;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) struct ImportEntry {
    /// The import specifier, as written.
    pub(crate) module: PathBuf,
    pub(crate) exported_name: String,
}

pub(crate) type ImportTable = HashMap<String, ImportEntry>;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(crate) fn build_import_table(program: &Program<'_>) -> ImportTable {
    let mut table = ImportTable::new();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if !is_runtime_import(import) {
            continue;
        }
        let module = PathBuf::from(crate::ast::js_literal(&import.source).as_ref());
        for specifier in import.specifiers.iter().flatten() {
            let (local, exported_name) = match specifier {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    (&s.local, "default".to_string())
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    (&s.local, "*".to_string())
                }
                // `import { type Button, helper }` binds no `Button` at runtime.
                ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => {
                    continue;
                }
                ImportDeclarationSpecifier::ImportSpecifier(s) => (
                    &s.local,
                    crate::ast::module_export_name(&s.imported).into_owned(),
                ),
            };
            table.insert(
                local.name.to_string(),
                ImportEntry {
                    module: module.clone(),
                    exported_name,
                },
            );
        }
    }
    table
}
