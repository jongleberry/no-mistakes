//! The import bindings of one file, keyed by local name. The specifiers stay
//! unresolved: the report resolves them with the request's resolver.

use crate::import_shape::is_runtime_import;
use crate::react_traits::analyze::import_table::{ImportEntry, ImportTable};
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
use std::path::PathBuf;

/// Each entry's `resolved_path` holds the import specifier.
pub(super) fn specifier_table(program: &Program<'_>) -> ImportTable {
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
                ImportDeclarationSpecifier::ImportSpecifier(s) => (
                    &s.local,
                    crate::ast::module_export_name(&s.imported).into_owned(),
                ),
            };
            table.insert(
                local.name.to_string(),
                ImportEntry {
                    resolved_path: module.clone(),
                    exported_name,
                },
            );
        }
    }
    table
}
