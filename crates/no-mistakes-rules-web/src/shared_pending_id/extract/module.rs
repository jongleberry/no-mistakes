//! Module imports, exports, and top-level unit discovery.

mod decls;
mod react;

pub(super) use react::{collect_react_hooks, ReactHooks};

use super::super::facts::{Export, FilePendingFacts, Target};
use no_mistakes_core::ast::{js_literal, module_export_name};
use oxc_ast::ast::{Expression, Function, ImportDeclarationSpecifier, Statement};

pub(super) enum TopUnit<'a> {
    Function {
        name: String,
        func: &'a Function<'a>,
    },
    Arrow {
        name: String,
        arrow: &'a oxc_ast::ast::ArrowFunctionExpression<'a>,
    },
}

pub(super) fn read_module<'a>(
    stmt: &'a Statement<'a>,
    facts: &mut FilePendingFacts,
) -> Vec<TopUnit<'a>> {
    let single = match stmt {
        Statement::ImportDeclaration(import) => read_import(import, facts),
        Statement::ExportAllDeclaration(all) => read_export_all(all, facts),
        Statement::ExportNamedDeclaration(named) => read_export_named(named, facts),
        Statement::ExportFromDeclaration(from) => read_export_from(from, facts),
        Statement::ExportDeclaration(e) => return decls::read_decl(&e.declaration, true, facts),
        Statement::FunctionDeclaration(f) => decls::read_fn(f, false, facts),
        Statement::VariableDeclaration(v) => return decls::read_var(v, false, facts),
        Statement::ExportDefaultDeclaration(e) => decls::read_default(e, facts),
        _ => None,
    };
    single.into_iter().collect()
}

fn read_import<'a>(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
    let source = js_literal(&import.source).into_owned();
    for spec in import.specifiers.iter().flatten() {
        let (local, imported) = match spec {
            ImportDeclarationSpecifier::ImportSpecifier(n) => {
                (&n.local, module_export_name(&n.imported))
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(d) => (&d.local, "default".into()),
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => (&ns.local, "*".into()),
        };
        facts.imports.insert(
            local.name.to_string(),
            (source.clone(), imported.into_owned()),
        );
    }
    None
}

fn read_export_all<'a>(
    all: &oxc_ast::ast::ExportAllDeclaration<'_>,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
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
    None
}

fn read_export_named<'a>(
    named: &oxc_ast::ast::ExportNamedDeclaration<'_>,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
    for spec in &named.specifiers {
        facts.exports.insert(
            module_export_name(&spec.exported).into_owned(),
            Export::Local(module_export_name(&spec.local).into_owned()),
        );
    }
    None
}

fn read_export_from<'a>(
    from: &oxc_ast::ast::ExportFromDeclaration<'_>,
    facts: &mut FilePendingFacts,
) -> Option<TopUnit<'a>> {
    let source = js_literal(&from.source).into_owned();
    for spec in &from.specifiers {
        facts.exports.insert(
            module_export_name(&spec.exported).into_owned(),
            Export::From(source.clone(), module_export_name(&spec.local).into_owned()),
        );
    }
    None
}

pub(super) fn unwrap_wrapper<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        expr = expr.without_parentheses();
        match expr {
            Expression::TSAsExpression(e) => expr = &e.expression,
            Expression::TSSatisfiesExpression(e) => expr = &e.expression,
            Expression::CallExpression(call) => {
                let is_wrap = match call.callee.without_parentheses() {
                    Expression::Identifier(id) => matches!(id.name.as_str(), "memo" | "forwardRef"),
                    Expression::StaticMemberExpression(m) => {
                        matches!(m.property.name.as_str(), "memo" | "forwardRef")
                    }
                    _ => false,
                };
                if is_wrap {
                    if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                        expr = arg;
                        continue;
                    }
                }
                break;
            }
            _ => break,
        }
    }
    expr
}

pub(super) fn target_for_expr(
    expr: &Expression<'_>,
    facts: &FilePendingFacts,
    scoping: &oxc_semantic::Scoping,
) -> Option<Target> {
    match expr.without_parentheses() {
        Expression::Identifier(id) => {
            module_binding(id, scoping)?;
            let name = id.name.as_str();
            if let Some((spec, imported)) = facts.imports.get(name) {
                Some(Target::Import(spec.clone(), imported.clone()))
            } else {
                Some(Target::Local(name.to_owned()))
            }
        }
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(obj) = member.object.without_parentheses() else {
                return None;
            };
            module_binding(obj, scoping)?;
            let prop = member.property.name.to_string();
            let (spec, imported) = facts.imports.get(obj.name.as_str())?;
            if imported == "*" {
                Some(Target::Import(spec.clone(), prop))
            } else {
                Some(Target::Member(spec.clone(), imported.clone(), prop))
            }
        }
        _ => None,
    }
}

pub(super) fn module_binding(
    id: &oxc_ast::ast::IdentifierReference<'_>,
    scoping: &oxc_semantic::Scoping,
) -> Option<()> {
    let sym = scoping.get_reference(id.reference_id()).symbol_id()?;
    (scoping.symbol_scope_id(sym) == scoping.root_scope_id()).then_some(())
}
