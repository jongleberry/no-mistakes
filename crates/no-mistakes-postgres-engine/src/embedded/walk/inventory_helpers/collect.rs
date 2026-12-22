use super::body::{summarize_function, BodySource, ModuleContext};
use super::body_stmts::summarize_expr_helper;
use super::model::{InventoryHelper, InventoryHelpers};
use super::sql_literal::collect_const_sql;
use crate::fx::FxHashMap;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Function, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use std::collections::HashSet;

pub(in crate::embedded::walk) fn collect<'a>(
    program: &'a Program<'a>,
    source: &'a str,
    executor_bindings: &'a HashSet<String>,
    scoped_factories: &'a HashSet<String>,
    imported_namespaces: &'a crate::fx::FxHashSet<String>,
    options: &'a crate::EmbeddedSqlOptions,
    functions: &'a super::super::resolve::LocalFunctions,
) -> InventoryHelpers {
    let mut out = InventoryHelpers::default();
    if !options.track_transaction_helpers {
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
        executor_bindings,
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
    if let Some(id) = func
        .id
        .as_ref()
        .filter(|id| !reassigned.contains(id.name.as_str()))
    {
        if let Some(helper) = summarize_fn_decl(func, ctx, out) {
            out.top_level.insert(id.name.to_string(), helper);
        }
    }
}

fn summarize_fn_decl<'a>(
    func: &'a Function<'a>,
    ctx: &ModuleContext<'a>,
    out: &mut InventoryHelpers,
) -> Option<InventoryHelper> {
    let body = (!func.generator).then_some(func.body.as_ref()).flatten()?;
    Some(summarize_function(
        ctx,
        &func.params,
        BodySource::Block(&body.statements),
        &[],
        out,
    ))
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
        if let Some(helper) = declarator
            .init
            .as_ref()
            .and_then(|init| summarize_expr_helper(ctx, init, &[], out))
        {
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
            let Some(helper) = summarize_fn_decl(func, ctx, out) else {
                return;
            };
            if let Some(id) = func
                .id
                .as_ref()
                .filter(|id| !reassigned.contains(id.name.as_str()))
            {
                out.top_level.insert(id.name.to_string(), helper.clone());
            }
            out.top_level.insert("default".to_owned(), helper);
        }
        _ => {
            if let Some(helper) = decl
                .as_expression()
                .and_then(|expr| summarize_expr_helper(ctx, expr, &[], out))
            {
                out.top_level.insert("default".to_owned(), helper);
            }
        }
    }
}
