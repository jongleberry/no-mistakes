use super::{ROUTER_PACKAGES, ROUTE_FACTORIES};
use no_mistakes_ts_facts::ast::{js_literal, member_property_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportNamedDeclaration, Expression, ImportDeclarationSpecifier,
    ModuleExportName, Program, Statement, VariableDeclaration,
};
use std::collections::HashSet;

pub(super) fn is_tanstack_route_export(program: &Program<'_>) -> bool {
    let (factories, namespaces) = collect_tanstack_imports(program);
    if factories.is_empty() && namespaces.is_empty() {
        return false;
    }
    let mut factory_vars = HashSet::new();
    let mut exported_locals = Vec::new();
    let mut direct_export = false;
    for stmt in &program.body {
        match stmt {
            Statement::VariableDeclaration(decl) => {
                collect_factory_vars(decl, &factories, &namespaces, &mut factory_vars);
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    let mut locals = HashSet::new();
                    collect_factory_vars(decl, &factories, &namespaces, &mut locals);
                    if locals.contains("Route") {
                        direct_export = true;
                    }
                    factory_vars.extend(locals);
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                collect_exported_route_locals(export, &mut exported_locals);
            }
            _ => {}
        }
    }
    direct_export
        || exported_locals
            .iter()
            .any(|local| factory_vars.contains(local))
}

fn collect_tanstack_imports(program: &Program<'_>) -> (HashSet<String>, HashSet<String>) {
    let mut factories = HashSet::new();
    let mut namespaces = HashSet::new();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        let source = js_literal(&import.source);
        if import.import_kind.is_type() || !is_tanstack_import(source.as_ref()) {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if !spec.import_kind.is_type() =>
                {
                    let imported = module_export_name_str(&spec.imported);
                    if ROUTE_FACTORIES.contains(&imported) {
                        factories.insert(spec.local.name.to_string());
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    namespaces.insert(spec.local.name.to_string());
                }
                _ => {}
            }
        }
    }
    (factories, namespaces)
}

fn collect_exported_route_locals(export: &ExportNamedDeclaration<'_>, out: &mut Vec<String>) {
    if export.export_kind.is_type() {
        return;
    }
    for spec in &export.specifiers {
        if !spec.export_kind.is_type() && module_export_name_str(&spec.exported) == "Route" {
            out.push(module_export_name_str(&spec.local).to_string());
        }
    }
}

fn collect_factory_vars(
    decl: &VariableDeclaration<'_>,
    factories: &HashSet<String>,
    namespaces: &HashSet<String>,
    out: &mut HashSet<String>,
) {
    for item in &decl.declarations {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&item.id, &item.init) {
            if is_route_factory_call(init, factories, namespaces) {
                out.insert(id.name.to_string());
            }
        }
    }
}

fn is_route_factory_call(
    expr: &Expression<'_>,
    factories: &HashSet<String>,
    namespaces: &HashSet<String>,
) -> bool {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    is_route_factory_callee(&call.callee, factories, namespaces)
}

fn is_route_factory_callee(
    expr: &Expression<'_>,
    factories: &HashSet<String>,
    namespaces: &HashSet<String>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => factories.contains(id.name.as_str()),
        Expression::CallExpression(call) => {
            is_route_factory_callee(&call.callee, factories, namespaces)
        }
        expr => {
            let Some(member) = expr.as_member_expression() else {
                return false;
            };
            if let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) {
                if namespaces.contains(id.name.as_str())
                    && member_property_name(member)
                        .is_some_and(|name| ROUTE_FACTORIES.contains(&name.as_ref()))
                {
                    return true;
                }
            }
            is_route_factory_callee(member.object(), factories, namespaces)
        }
    }
}

fn module_export_name_str<'a>(name: &'a ModuleExportName<'a>) -> &'a str {
    match name {
        ModuleExportName::IdentifierName(id) => id.name.as_str(),
        ModuleExportName::IdentifierReference(id) => id.name.as_str(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or_default(),
    }
}

fn is_tanstack_import(source: &str) -> bool {
    ROUTER_PACKAGES.contains(&source)
        || matches!(
            source,
            "@tanstack/react-start/server" | "@tanstack/solid-start/server"
        )
}
