//! Top-level import, export, and binding extraction for `gh-api-argument-safety`.

use super::extract_calls::{expr_to_local, extract_forward_fn};
use super::{ExportEntry, FileSummary, LocalExpr};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDeclaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, ExportNamedDeclaration, Expression, ImportDeclarationSpecifier,
    ModuleExportName, Program, PropertyKey, Statement, VariableDeclarationKind,
};
use std::collections::BTreeMap;

pub(super) fn extract_summary(program: &Program<'_>) -> FileSummary {
    let mut summary = FileSummary::default();
    let mut raw_locals: BTreeMap<String, LocalExpr> = BTreeMap::new();
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(decl) => {
                let Some(source) = decl.source.value.as_str().map(str::to_owned) else { continue };
                for spec in decl.specifiers.iter().flatten() {
                    let (local, expr) = match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(s) => {
                            let Some(export) = export_name(&s.imported) else { continue };
                            (s.local.name.to_string(), LocalExpr::Import { source: source.clone(), export })
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                            (s.local.name.to_string(), LocalExpr::Namespace(source.clone()))
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                            (s.local.name.to_string(), LocalExpr::Namespace(source.clone()))
                        }
                    };
                    raw_locals.insert(local, expr);
                }
            }
            Statement::VariableDeclaration(decl) => {
                let immutable = decl.kind == VariableDeclarationKind::Const;
                for d in &decl.declarations {
                    if !immutable {
                        if let BindingPattern::BindingIdentifier(id) = &d.id {
                            summary.reassigned.insert(id.name.to_string());
                        }
                    } else if let Some(init) = &d.init {
                        record_binding(&d.id, init, &mut raw_locals, &mut summary);
                    }
                }
            }
            Statement::FunctionDeclaration(func) => {
                if let (Some(id), Some(fwd)) = (&func.id, extract_forward_fn(func)) {
                    summary.forwarded_body_offsets.insert(fwd.body_call_offset);
                    raw_locals.insert(id.name.to_string(), LocalExpr::Forward(fwd));
                }
            }
            Statement::ExportNamedDeclaration(decl) => extract_named_export(decl, &mut summary),
            Statement::ExportFromDeclaration(decl) => extract_from_export(decl, &mut summary),
            Statement::ExportDeclaration(decl) => extract_inline_export(decl, &mut raw_locals, &mut summary),
            Statement::ExportDefaultDeclaration(decl) => extract_default_export(&decl.declaration, &mut summary),
            Statement::ExportAllDeclaration(decl) => {
                if let Some(src) = decl.source.value.as_str() {
                    summary.star_reexports.push(src.to_owned());
                }
            }
            Statement::ExpressionStatement(s) => extract_cjs_export(&s.expression, &mut summary),
            _ => {}
        }
    }
    summary.locals = raw_locals.into_iter().filter(|(k, _)| !summary.reassigned.contains(k)).collect();
    summary
}

fn record_binding(
    pat: &BindingPattern<'_>,
    init: &Expression<'_>,
    locals: &mut BTreeMap<String, LocalExpr>,
    summary: &mut FileSummary,
) {
    let init = unwrap_expr(init);
    match pat {
        BindingPattern::BindingIdentifier(id) => {
            if let Some(local) = expr_to_local(init, summary) {
                locals.insert(id.name.to_string(), local);
            }
        }
        BindingPattern::ObjectPattern(obj) => {
            let Some(base) = expr_to_local(init, summary) else { return };
            for prop in &obj.properties {
                if matches!(prop.value, BindingPattern::AssignmentPattern(_)) { continue; }
                let (Some(key), BindingPattern::BindingIdentifier(val)) = (prop_key_name(&prop.key), &prop.value) else { continue };
                let member = match &base {
                    LocalExpr::Namespace(source) => LocalExpr::Import { source: source.clone(), export: key },
                    _ => LocalExpr::Member(Box::new(base.clone()), key),
                };
                locals.insert(val.name.to_string(), member);
            }
        }
        _ => {}
    }
}

fn extract_named_export(decl: &ExportNamedDeclaration<'_>, summary: &mut FileSummary) {
    for spec in &decl.specifiers {
        if let (Some(exported), Some(local)) = (export_name(&spec.exported), export_name(&spec.local)) {
            summary.exports.insert(exported, ExportEntry::Local(LocalExpr::Ident(local)));
        }
    }
}

fn extract_from_export(decl: &ExportFromDeclaration<'_>, summary: &mut FileSummary) {
    let Some(src) = decl.source.value.as_str().map(str::to_owned) else { return };
    for spec in &decl.specifiers {
        if let (Some(exported), Some(local)) = (export_name(&spec.exported), export_name(&spec.local)) {
            summary.exports.insert(exported, ExportEntry::Reexport { source: src.clone(), export: local });
        }
    }
}

fn extract_inline_export(
    decl: &ExportDeclaration<'_>,
    locals: &mut BTreeMap<String, LocalExpr>,
    summary: &mut FileSummary,
) {
    match &decl.declaration {
        Declaration::VariableDeclaration(var) if var.kind == VariableDeclarationKind::Const => {
            for d in &var.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init) {
                    if let Some(local) = expr_to_local(init, summary) {
                        let name = id.name.to_string();
                        locals.insert(name.clone(), local.clone());
                        summary.exports.insert(name, ExportEntry::Local(local));
                    }
                }
            }
        }
        Declaration::FunctionDeclaration(func) => {
            if let (Some(id), Some(fwd)) = (&func.id, extract_forward_fn(func)) {
                summary.forwarded_body_offsets.insert(fwd.body_call_offset);
                let name = id.name.to_string();
                let local = LocalExpr::Forward(fwd);
                locals.insert(name.clone(), local.clone());
                summary.exports.insert(name, ExportEntry::Local(local));
            }
        }
        _ => {}
    }
}

fn extract_default_export(decl: &ExportDefaultDeclarationKind<'_>, summary: &mut FileSummary) {
    if let Some(expr) = decl.as_expression() {
        if let Some(local) = expr_to_local(expr, summary) {
            summary.exports.insert("default".to_owned(), ExportEntry::Local(local));
        }
    } else if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = decl {
        if let Some(fwd) = extract_forward_fn(f) {
            summary.forwarded_body_offsets.insert(fwd.body_call_offset);
            summary.exports.insert("default".to_owned(), ExportEntry::Local(LocalExpr::Forward(fwd)));
        }
    }
}

fn extract_cjs_export(expr: &Expression<'_>, summary: &mut FileSummary) {
    let Expression::AssignmentExpression(assign) = unwrap_expr(expr) else { return };
    let oxc_ast::ast::AssignmentTarget::StaticMemberExpression(member) = &assign.left else { return };
    let prop = member.property.name.to_string();
    let Some(rhs) = expr_to_local(&assign.right, summary) else { return };
    if matches!(&member.object, Expression::Identifier(id) if id.name == "exports") {
        summary.exports.insert(prop, ExportEntry::Local(rhs));
    } else if matches!(&member.object, Expression::Identifier(id) if id.name == "module") && prop == "exports" {
        summary.exports.insert("default".to_owned(), ExportEntry::Local(rhs));
    }
}

fn export_name(name: &ModuleExportName<'_>) -> Option<String> {
    match name {
        ModuleExportName::IdentifierName(id) => Some(id.name.to_string()),
        ModuleExportName::IdentifierReference(id) => Some(id.name.to_string()),
        ModuleExportName::StringLiteral(s) => s.value.as_str().map(str::to_owned),
    }
}

fn prop_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.to_string()),
        PropertyKey::StringLiteral(s) => s.value.as_str().map(str::to_owned),
        _ => None,
    }
}

pub(in super::super) use super::extract_calls::{static_str, unwrap_expr};
