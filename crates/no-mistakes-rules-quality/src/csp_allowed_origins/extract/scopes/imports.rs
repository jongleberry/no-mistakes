use super::{LexicalScopes, ScopeBinding};
use crate::csp_allowed_origins::extract::registries::for_each_value_named_import;
use crate::csp_allowed_origins::finite::FiniteExpr;
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportOrExportKind, ModuleExportName, Program, Statement,
    VariableDeclarationKind,
};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

pub(super) fn collect_value_imports(
    program: &Program<'_>,
    importer: &Path,
    bindings: &mut HashMap<String, ScopeBinding>,
) {
    for_each_value_named_import(
        program,
        importer,
        |local, module, export_name| match bindings.entry(local.to_owned()) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.insert(ScopeBinding::Unknown);
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(ScopeBinding::Finite(FiniteExpr::Imported {
                    module,
                    export_name,
                }));
            }
        },
    );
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
