//! Module-level const object collection and `Object` global shadowing detection.
use super::super::unwrap_ts_wrappers;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::derived_arrays::{eval_object_literal, Ctx, Val, Vals};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, ImportOrExportKind,
    Program, Statement, VariableDeclarator,
};

pub(in super::super) fn program_shadows_object(program: &Program<'_>) -> bool {
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(import)
                if import.import_kind != ImportOrExportKind::Type =>
            {
                if import.specifiers.iter().flatten().any(|spec| match spec {
                    ImportDeclarationSpecifier::ImportSpecifier(s) => s.local.name == "Object",
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                        s.local.name == "Object"
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        s.local.name == "Object"
                    }
                }) {
                    return true;
                }
            }
            Statement::VariableDeclaration(decl) => {
                if has_object_binding(decl) {
                    return true;
                }
            }
            Statement::FunctionDeclaration(f)
                if f.id.as_ref().is_some_and(|id| id.name == "Object") =>
            {
                return true
            }
            Statement::ClassDeclaration(c)
                if c.id.as_ref().is_some_and(|id| id.name == "Object") =>
            {
                return true
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(decl) if has_object_binding(decl) => return true,
                Declaration::FunctionDeclaration(f)
                    if f.id.as_ref().is_some_and(|id| id.name == "Object") =>
                {
                    return true
                }
                Declaration::ClassDeclaration(c)
                    if c.id.as_ref().is_some_and(|id| id.name == "Object") =>
                {
                    return true
                }
                _ => {}
            },
            _ => {}
        }
    }
    false
}

fn has_object_binding(decl: &oxc_ast::ast::VariableDeclaration<'_>) -> bool {
    decl.declarations
        .iter()
        .any(|d| matches!(&d.id, BindingPattern::BindingIdentifier(id) if id.name == "Object"))
}

pub(in super::super) struct ObjectContext<'a> {
    pub(in super::super) vals: &'a Vals,
    pub(in super::super) strings: &'a FxHashMap<String, String>,
    pub(in super::super) imports: &'a FxHashSet<String>,
    pub(in super::super) object_shadowed: bool,
    pub(in super::super) source: &'a str,
}

pub(in super::super) fn maybe_record_const_object(
    item: &VariableDeclarator<'_>,
    env: ObjectContext<'_>,
    const_objects: &mut FxHashMap<String, Val>,
    safe: &mut FxHashSet<u32>,
    spreads: &mut Vec<(String, String)>,
) {
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return;
    };
    let Some(Expression::ObjectExpression(object)) = item.init.as_ref().map(unwrap_ts_wrappers)
    else {
        return;
    };
    let (val, reads) = {
        let ctx = Ctx::new(env.vals, env.source)
            .with_const_strings(env.strings)
            .with_const_objects(const_objects)
            .with_import_names(env.imports)
            .with_object_shadowed(env.object_shadowed);
        let Ok(val) = eval_object_literal(object, &ctx) else {
            return;
        };
        (val, ctx.receiver_reads().collect::<Vec<_>>())
    };
    for (span, root) in reads {
        safe.insert(span);
        spreads.push((id.name.to_string(), root));
    }
    const_objects.insert(id.name.to_string(), val);
}
