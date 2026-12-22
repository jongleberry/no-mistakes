use super::{LexicalScopes, ScopeBinding};
use crate::csp_allowed_origins::finite::FiniteExpr;
use no_mistakes_ts_analysis::ts_resolver::{normalize_path, resolve_import, TsConfig};
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, ImportOrExportKind, ModuleExportName,
    Program, Statement, VariableDeclarationKind,
};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub(super) fn collect_value_imports(
    program: &Program<'_>,
    importer: &Path,
    bindings: &mut HashMap<String, ScopeBinding>,
) {
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind != ImportOrExportKind::Value {
            continue;
        }
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source);
        let Some(module) = resolve_import(specifier.as_ref(), importer, &TsConfig::default())
        else {
            continue;
        };
        let module = normalize_path(&module);
        for spec in specifiers {
            let ImportDeclarationSpecifier::ImportSpecifier(named) = spec else {
                continue;
            };
            if named.import_kind != ImportOrExportKind::Value {
                continue;
            }
            let local = named.local.name.to_string();
            match bindings.entry(local) {
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    entry.insert(ScopeBinding::Unknown);
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(ScopeBinding::Finite(FiniteExpr::Imported {
                        module: module.clone(),
                        export_name: no_mistakes_ts_facts::ast::module_export_name(&named.imported)
                            .into_owned(),
                    }));
                }
            }
        }
    }
}

pub(super) fn exported_finite_strings(
    scopes: &LexicalScopes,
    program: &Program<'_>,
) -> BTreeMap<String, Vec<String>> {
    let mut exports = BTreeMap::new();
    for stmt in &program.body {
        match stmt {
            Statement::ExportNamedDeclaration(export)
                if export.export_kind == ImportOrExportKind::Value =>
            {
                for spec in &export.specifiers {
                    if spec.export_kind != ImportOrExportKind::Value {
                        continue;
                    }
                    let ModuleExportName::IdentifierReference(local) = &spec.local else {
                        continue;
                    };
                    if let Some(values) = scopes
                        .lookup(local.name.as_str())
                        .and_then(FiniteExpr::as_local)
                    {
                        let name = no_mistakes_ts_facts::ast::module_export_name(&spec.exported);
                        exports.insert(name.into_owned(), values.to_vec());
                    }
                }
            }
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(decl) = &export.declaration else {
                    continue;
                };
                if decl.kind != VariableDeclarationKind::Const {
                    continue;
                }
                for declarator in &decl.declarations {
                    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                        continue;
                    };
                    if let Some(values) = scopes
                        .lookup(id.name.as_str())
                        .and_then(FiniteExpr::as_local)
                    {
                        exports.insert(id.name.to_string(), values.to_vec());
                    }
                }
            }
            _ => {}
        }
    }
    exports
}
