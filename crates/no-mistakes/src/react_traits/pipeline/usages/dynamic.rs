//! Inline Next.js loaders bind a JSX name to an export just like an import.
//! Keep the specifier unresolved so the usual linker handles aliases and barrels.

use crate::react_traits::analyze::import_table::{ImportEntry, ImportTable};
use crate::react_traits::analyze::same_file::loaded;
use oxc_ast::ast::{Declaration, Expression, Program, Statement, VariableDeclarationKind};
use std::path::Path;

pub(super) fn bindings(program: &Program<'_>, imports: &ImportTable) -> ImportTable {
    let mut bindings = ImportTable::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(decl) => decl,
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(decl) = &export.declaration else {
                    continue;
                };
                decl
            }
            _ => continue,
        };
        if declaration.kind != VariableDeclarationKind::Const {
            continue;
        }
        for decl in &declaration.declarations {
            let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init) else {
                continue;
            };
            if let Some(entry) = binding(init, imports) {
                bindings.insert(id.name.to_string(), entry);
            }
        }
    }
    bindings
}

fn binding(init: &Expression<'_>, imports: &ImportTable) -> Option<ImportEntry> {
    let Expression::CallExpression(call) = init.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(factory) = &call.callee else {
        return None;
    };
    let entry = imports.get(factory.name.as_str())?;
    if entry.module != Path::new("next/dynamic") || entry.exported_name != "default" {
        return None;
    }
    let (module, exported_name) = loaded(call.arguments.first()?.as_expression()?)?;
    Some(ImportEntry {
        module: module.into(),
        exported_name,
    })
}
