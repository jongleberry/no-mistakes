use no_mistakes_core::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, ImportOrExportKind, Program,
    PropertyKey, Statement, VariableDeclaration,
};
use oxc_semantic::{Scoping, SymbolId};

pub(super) enum ImportedBinding {
    Direct { module: String, export: String },
    Namespace { module: String },
    CjsModule { module: String },
}

pub(super) fn collect_imported_bindings(
    program: &Program<'_>,
    scoping: &Scoping,
) -> FxHashMap<SymbolId, ImportedBinding> {
    let mut bindings = FxHashMap::default();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import)
                if import.import_kind != ImportOrExportKind::Type =>
            {
                let module = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
                for specifier in import.specifiers.iter().flatten() {
                    match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(named)
                            if named.import_kind != ImportOrExportKind::Type =>
                        {
                            let export =
                                no_mistakes_ts_facts::ast::module_export_name(&named.imported)
                                    .into_owned();
                            bindings.insert(
                                named.local.symbol_id(),
                                ImportedBinding::Direct {
                                    module: module.clone(),
                                    export,
                                },
                            );
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                            bindings.insert(
                                default.local.symbol_id(),
                                ImportedBinding::Direct {
                                    module: module.clone(),
                                    export: "default".into(),
                                },
                            );
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                            bindings.insert(
                                ns.local.symbol_id(),
                                ImportedBinding::Namespace {
                                    module: module.clone(),
                                },
                            );
                        }
                        _ => {}
                    }
                }
            }
            Statement::VariableDeclaration(decl) => {
                collect_require_bindings(decl, scoping, &mut bindings);
            }
            _ => {}
        }
    }
    bindings
}

fn collect_require_bindings(
    decl: &VariableDeclaration<'_>,
    scoping: &Scoping,
    bindings: &mut FxHashMap<SymbolId, ImportedBinding>,
) {
    for declarator in &decl.declarations {
        let Some(module) = declarator
            .init
            .as_ref()
            .and_then(|init| static_require_specifier(init, scoping))
        else {
            continue;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                bindings.insert(id.symbol_id(), ImportedBinding::CjsModule { module });
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    if prop.key.is_computed() {
                        continue;
                    }
                    let Some(export) = static_property_key(&prop.key) else {
                        continue;
                    };
                    if let BindingPattern::BindingIdentifier(id) = &prop.value {
                        bindings.insert(
                            id.symbol_id(),
                            ImportedBinding::Direct {
                                module: module.clone(),
                                export,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

fn static_require_specifier(expr: &Expression<'_>, scoping: &Scoping) -> Option<String> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if callee.name != "require"
        || scoping
            .get_reference(callee.reference_id())
            .symbol_id()
            .is_some()
        || call.arguments.len() != 1
    {
        return None;
    }
    let arg = call.arguments[0].as_expression().map(unwrap_ts_wrappers)?;
    match arg {
        Expression::StringLiteral(lit) => {
            Some(no_mistakes_ts_facts::ast::js_literal(lit).into_owned())
        }
        _ => None,
    }
}

fn static_property_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
        PropertyKey::StaticStringLiteral(lit) | PropertyKey::StringLiteral(lit) => {
            lit.value.as_str().map(str::to_owned)
        }
        _ => None,
    }
}
