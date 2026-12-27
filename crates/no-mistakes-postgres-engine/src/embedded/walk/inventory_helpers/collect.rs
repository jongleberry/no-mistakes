use super::body::{summarize_function, BodySource, ModuleContext};
use super::body_stmts::summarize_expr_helper;
use super::{InventoryHelper, InventoryHelpers};

use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Function, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use std::collections::HashSet;

pub(in crate::embedded::walk) fn collect<'a>(
    program: &'a Program<'a>,
    executor_bindings: &'a HashSet<String>,

    imported_namespaces: &'a crate::fx::FxHashSet<String>,
    library: crate::fx::FxHashSet<String>,
    options: &'a crate::EmbeddedSqlOptions,
) -> InventoryHelpers {
    let mut out = InventoryHelpers::default();
    if !options.track_transaction_helpers {
        return out;
    }
    let reassigned =
        super::super::resolve::functions::reassigned::ReassignedNames::collect(program);
    let opened = crate::fx::FxHashSet::default();
    let scan = super::body_scan::scan(program);
    let module_objects = super::body_copy::module_objects(program);
    let object_changes = super::object_changes::object_changes(program);
    let mut errors = crate::fx::FxHashSet::default();
    let (value_uses, collections) = super::value_uses::value_uses(program, &mut errors);
    let identity_stores = scan.stores.proven().collect();
    out.value_uses = value_uses.clone();
    out.collections = collections;
    out.library_statements = super::library_statements::library_statements(program, options);
    let statements = out.library_statements.clone();
    let openers = super::library_statements::openers(program, options);
    let ctx = ModuleContext {
        errors: &errors,
        openers: &openers,
        library_statements: &statements,
        executor_bindings,
        value_uses: &value_uses,
        identity_stores: &identity_stores,
        imported_namespaces,
        library: &library,
        opened: &opened,
        module_objects: &module_objects,
        object_changes: &object_changes,
        derived: &crate::fx::FxHashSet::default(),
        unused_results: &scan.unused_results,
        sql_names: &scan.sql,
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
    super::opened_sql::request(program, &library, &statements, &mut out);
    out.library = library;
    out.sql_names = scan.sql;
    out.identity_stores = identity_stores;
    out.module_objects = module_objects;
    out.object_changes = object_changes;
    for helper in out.top_level.values().chain(out.scoped.values()) {
        for effect in &helper.effects {
            if let super::InventoryEffect::DirectSql { call_span, .. } = effect {
                out.queries.entry(*call_span).or_default();
            }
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
