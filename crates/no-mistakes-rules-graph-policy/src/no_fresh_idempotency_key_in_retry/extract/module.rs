//! Module imports, exports, and top-level alias/function discovery.

use super::super::facts::{Export, FileFacts, Target};
use no_mistakes_core::ast::{js_literal, module_export_name};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    Expression, ImportDeclarationSpecifier, Statement,
};

pub(super) fn read_imports_exports(body: &[Statement<'_>], facts: &mut FileFacts) {
    for stmt in body {
        match stmt {
            Statement::ImportDeclaration(import) => read_import(import, facts),
            Statement::ExportAllDeclaration(all) => read_export_all(all, facts),
            Statement::ExportNamedDeclaration(named) => read_export_named(named, facts),
            Statement::ExportFromDeclaration(from) => read_export_from(from, facts),
            Statement::ExportDeclaration(export) => read_decl(&export.declaration, true, facts),
            Statement::ExportDefaultDeclaration(default) => read_default(default, facts),
            _ => {}
        }
    }
}

fn read_import(import: &oxc_ast::ast::ImportDeclaration<'_>, facts: &mut FileFacts) {
    if matches!(js_literal(&import.source).as_ref(), "http" | "node:http") {
        for spec in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(item) = spec {
                if module_export_name(&item.imported) == "ClientRequest" {
                    facts
                        .client_requests
                        .push(item.local.symbol_id().index() as super::super::facts::SymId);
                }
            }
        }
    }
    if import.import_kind.is_type() {
        return;
    }
    let source = js_literal(&import.source).into_owned();
    for spec in import.specifiers.iter().flatten() {
        let (local, imported) = match spec {
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                if named.import_kind.is_type() {
                    continue;
                }
                (&named.local, module_export_name(&named.imported))
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                (&default.local, "default".into())
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => (&ns.local, "*".into()),
        };
        facts.imports.insert(
            local.name.to_string(),
            (source.clone(), imported.into_owned()),
        );
    }
}

fn read_export_all(all: &oxc_ast::ast::ExportAllDeclaration<'_>, facts: &mut FileFacts) {
    if all.export_kind.is_type() {
        return;
    }
    let source = js_literal(&all.source).into_owned();
    match &all.exported {
        Some(name) => {
            facts.exports.insert(
                module_export_name(name).into_owned(),
                Export::Namespace(source),
            );
        }
        None => facts.stars.push(source),
    }
}

fn read_export_named(named: &oxc_ast::ast::ExportNamedDeclaration<'_>, facts: &mut FileFacts) {
    if named.export_kind.is_type() {
        return;
    }
    for spec in &named.specifiers {
        if spec.export_kind.is_type() {
            continue;
        }
        facts.exports.insert(
            module_export_name(&spec.exported).into_owned(),
            Export::Local(module_export_name(&spec.local).into_owned()),
        );
    }
}

fn read_export_from(from: &oxc_ast::ast::ExportFromDeclaration<'_>, facts: &mut FileFacts) {
    if from.export_kind.is_type() {
        return;
    }
    let source = js_literal(&from.source).into_owned();
    for spec in &from.specifiers {
        if spec.export_kind.is_type() {
            continue;
        }
        facts.exports.insert(
            module_export_name(&spec.exported).into_owned(),
            Export::From(source.clone(), module_export_name(&spec.local).into_owned()),
        );
    }
}

fn read_decl(decl: &Declaration<'_>, exported: bool, facts: &mut FileFacts) {
    match decl {
        Declaration::FunctionDeclaration(func) => {
            if let Some(id) = &func.id {
                if exported {
                    let name = id.name.to_string();
                    facts.exports.insert(name.clone(), Export::Local(name));
                }
            }
        }
        Declaration::VariableDeclaration(var) => read_var_aliases(var, exported, facts),
        _ => {}
    }
}

fn read_var_aliases(
    var: &oxc_ast::ast::VariableDeclaration<'_>,
    exported: bool,
    facts: &mut FileFacts,
) {
    for decl in &var.declarations {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            continue;
        };
        let name = id.name.to_string();
        if exported {
            facts
                .exports
                .insert(name.clone(), Export::Local(name.clone()));
        }
    }
}

fn read_default(default: &ExportDefaultDeclaration<'_>, facts: &mut FileFacts) {
    match &default.declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
            let name = func.id.as_ref().map_or("default", |id| id.name.as_str());
            facts
                .exports
                .insert("default".into(), Export::Local(name.to_owned()));
        }
        other => {
            let Some(expr) = other.as_expression() else {
                return;
            };
            match super::callee::unwrap_expr(expr) {
                Expression::Identifier(id) => {
                    facts
                        .exports
                        .insert("default".into(), Export::Local(id.name.to_string()));
                }
                _ => {
                    facts
                        .exports
                        .insert("default".into(), Export::Local("default".into()));
                }
            }
        }
    }
}

pub(super) fn append_member(mut base: Target, extra: &[String]) -> Target {
    match &mut base {
        Target::Local(_) if !extra.is_empty() => return Target::Global("<unknown>".into()),
        Target::Local(_) => {}
        Target::Import {
            specifier,
            imported,
            member_path,
        } if imported == "*" && member_path.is_empty() => {
            return super::callee::target_from_import(specifier, imported, extra.to_vec());
        }
        Target::Global(path) => {
            for seg in extra {
                path.push('.');
                path.push_str(seg);
            }
        }
        Target::Import { member_path, .. } | Target::ModuleLocal { member_path, .. } => {
            member_path.extend(extra.iter().cloned());
        }
    }
    base
}
