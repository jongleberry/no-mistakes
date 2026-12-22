use super::body::{summarize_function, BodySource, ModuleContext};
use super::model::{HelperCallee, InventoryHelper, InventoryHelpers};
use super::sql_literal::collect_const_sql;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    Function, Program, Statement, VariableDeclaration, VariableDeclarationKind,
};
use std::collections::HashSet;

pub(in crate::embedded::walk) fn collect<'a>(
    program: &'a Program<'a>,
    enabled: bool,
    source: &'a str,
    scoped_factories: &'a HashSet<String>,
    imported_namespaces: &'a crate::fx::FxHashSet<String>,
    options: &'a crate::EmbeddedSqlOptions,
    functions: &'a super::super::resolve::LocalFunctions,
) -> InventoryHelpers {
    let mut out = InventoryHelpers::default();
    if !enabled {
        return out;
    }
    let reassigned =
        super::super::resolve::functions::reassigned::ReassignedNames::collect(program);
    let mut module_sql = FxHashMap::default();
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) => {
                collect_const_sql(decl, options, functions, &mut module_sql);
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    collect_const_sql(decl, options, functions, &mut module_sql);
                }
            }
            _ => {}
        }
    }
    let ctx = ModuleContext {
        source,
        scoped_factories,
        imported_namespaces,
        options,
        functions,
        module_sql: &module_sql,
    };
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(func) => {
                record_named_function(func, &reassigned, &ctx, &mut out);
            }
            Statement::VariableDeclaration(decl) => {
                record_const_functions(decl, &reassigned, &ctx, &mut out);
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(func) => {
                    record_named_function(func, &reassigned, &ctx, &mut out);
                }
                Declaration::VariableDeclaration(decl) => {
                    record_const_functions(decl, &reassigned, &ctx, &mut out);
                }
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                record_default_export(&export.declaration, &reassigned, &ctx, &mut out);
            }
            _ => {}
        }
    }
    out
}

fn record_named_function<'a>(
    func: &'a Function<'a>,
    reassigned: &super::super::resolve::functions::reassigned::ReassignedNames,
    ctx: &ModuleContext<'a>,
    out: &mut InventoryHelpers,
) {
    let Some(id) = func.id.as_ref() else {
        return;
    };
    if func.generator || reassigned.contains(id.name.as_str()) {
        return;
    }
    let Some(body) = func.body.as_ref() else {
        return;
    };
    let helper = summarize_function(ctx, &func.params, BodySource::Block(&body.statements), out);
    out.top_level.insert(id.name.to_string(), helper);
}

fn record_const_functions<'a>(
    decl: &'a VariableDeclaration<'a>,
    reassigned: &super::super::resolve::functions::reassigned::ReassignedNames,
    ctx: &ModuleContext<'a>,
    out: &mut InventoryHelpers,
) {
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            continue;
        };
        if reassigned.contains(id.name.as_str()) {
            continue;
        }
        let Some(init) = declarator.init.as_ref() else {
            continue;
        };
        if let Some(helper) = summarize_expr_helper(ctx, init, out) {
            out.top_level.insert(id.name.to_string(), helper);
        }
    }
}

fn record_default_export<'a>(
    decl: &'a ExportDefaultDeclarationKind<'a>,
    reassigned: &super::super::resolve::functions::reassigned::ReassignedNames,
    ctx: &ModuleContext<'a>,
    out: &mut InventoryHelpers,
) {
    match decl {
        ExportDefaultDeclarationKind::FunctionDeclaration(func) => {
            if func.generator {
                return;
            }
            let Some(body) = func.body.as_ref() else {
                return;
            };
            let helper =
                summarize_function(ctx, &func.params, BodySource::Block(&body.statements), out);
            if let Some(id) = func.id.as_ref() {
                if !reassigned.contains(id.name.as_str()) {
                    out.top_level.insert(id.name.to_string(), helper.clone());
                }
            }
            out.top_level.insert("default".to_owned(), helper);
        }
        _ => {
            if let Some(expr) = decl.as_expression() {
                if let Some(helper) = summarize_expr_helper(ctx, expr, out) {
                    out.top_level.insert("default".to_owned(), helper);
                }
            }
        }
    }
}

pub(super) fn summarize_expr_helper<'a>(
    ctx: &ModuleContext<'a>,
    init: &'a Expression<'a>,
    out: &mut InventoryHelpers,
) -> Option<InventoryHelper> {
    match unwrap_ts_wrappers(init) {
        Expression::ArrowFunctionExpression(arrow) => {
            let body = if let Some(expr) = arrow.body.as_expression() {
                BodySource::Expression(expr)
            } else if let ArrowFunctionBody::FunctionBody(block) = &arrow.body {
                BodySource::Block(&block.statements)
            } else {
                return None;
            };
            Some(summarize_function(ctx, &arrow.params, body, out))
        }
        Expression::FunctionExpression(func) if !func.generator => {
            let body = func.body.as_ref()?;
            Some(summarize_function(
                ctx,
                &func.params,
                BodySource::Block(&body.statements),
                out,
            ))
        }
        Expression::Identifier(target) => Some(InventoryHelper {
            alias: Some(HelperCallee::Name(target.name.to_string())),
            ..InventoryHelper::default()
        }),
        Expression::StaticMemberExpression(member) if !member.optional => {
            if let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) {
                if ctx.imported_namespaces.contains(ns.name.as_str()) {
                    return Some(InventoryHelper {
                        alias: Some(HelperCallee::Member(
                            ns.name.to_string(),
                            member.property.name.to_string(),
                        )),
                        ..InventoryHelper::default()
                    });
                }
            }
            None
        }
        _ => None,
    }
}
