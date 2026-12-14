use super::{
    expression_options, import_bindings, objects, shared, top_level_function_bodies, Ctx,
    ImportBinding, Options,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use anyhow::Result;
use deadline_projection::spread_project_options;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program, Statement};
use std::path::Path;

mod calls;
pub(super) mod conditional;
mod deadline_projection;
mod exports;
mod members;
pub(super) use exports::{imported_reexport, named_export_object, shadows_star, sourced_reexport};

pub(super) fn project_options(
    object: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    // Skip superseded declarations, retaining uncertainty from later opaque keys.
    let mut selection = super::entries::Selection::default();
    for property in object.properties.iter().rev() {
        let projects = match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                match crate::ast::property_key_name(&p.key).as_deref() {
                    Some("projects") => Some(expression_options(&p.value, ctx)?),
                    None if p.key.is_computed() => None,
                    _ => continue,
                }
            }
            ObjectPropertyKind::MethodProperty(p) => {
                match crate::ast::property_key_name(&p.key).as_deref() {
                    Some("projects") => Some(Vec::new()),
                    None if p.key.is_computed() => None,
                    _ => continue,
                }
            }
            ObjectPropertyKind::SpreadProperty(p) => spread_project_options(&p.argument, ctx)?,
        };
        if selection.accept(projects) {
            break;
        }
    }
    Ok(selection.finish())
}

fn spread_project_options_inner(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => project_options(object, ctx).map(Some),
        Expression::ConditionalExpression(_) | Expression::LogicalExpression(_)
            if conditional::preserves_selection(expression, ctx) =>
        {
            Ok(Some(super::entries::absent()))
        }
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(expression) = ctx.bindings.get(name).copied() {
                return ctx.with_binding_scope(name, expression, |scope_ctx| {
                    let Some(object) = calls::bound_object(name, scope_ctx) else {
                        return Ok(None);
                    };
                    let key = format!("object:{}:{}", object.span.start, object.span.end);
                    if !scope_ctx.object_seen.insert(key.clone()) {
                        return Ok(None);
                    }
                    let result = project_options(object, scope_ctx).map(Some);
                    scope_ctx.object_seen.remove(&key);
                    result
                });
            }
            if let Some(import) = ctx.imports.get(name).cloned() {
                return imported_project_options(&import, ctx.path, ctx);
            }
            Ok(None)
        }
        Expression::StaticMemberExpression(member) => namespace_member_project_options(member, ctx),
        Expression::CallExpression(call) if call.arguments.is_empty() => {
            calls::call_project_options(&call.callee, ctx)
        }
        _ => Ok(None),
    }
}

pub(super) fn namespace_member_project_options<T: members::Profile>(
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<T>> {
    let Expression::Identifier(object) = &member.object else {
        return Ok(None);
    };
    let Some(import) = ctx.imports.get(object.name.as_str()).cloned() else {
        return members::local_member_project_options(
            object.name.as_str(),
            member.property.name.as_str(),
            ctx,
        );
    };
    if import.imported != "*" {
        return members::imported_member_project_options(
            &import,
            member.property.name.as_str(),
            ctx.path,
            ctx,
        )
        .map(Option::flatten);
    }
    let binding = ImportBinding {
        source: import.source,
        imported: member.property.name.to_string(),
    };
    T::namespace(&binding, ctx)
}

fn imported_project_options(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    let Some(path) = ctx.resolver.resolve(&import.source, base_path) else {
        return Ok(None);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(None);
    }
    let result = match read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => with_program(&path, &source, |program, source| {
            exported_project_options(program, source, import.imported.as_str(), &path, ctx)
        })
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    result
}

fn exported_project_options(
    program: &Program<'_>,
    source: &str,
    exported: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    let mut bindings = shared::top_level_object_bindings(program);
    let reassigned = super::written_binding_names(program, &bindings);
    crate::playwright::playwright_config::exclude_written(program, &mut bindings);
    let object = if exported == "default" {
        shared::default_export_object(program, &bindings)
            .or_else(|| named_export_object(program, exported, &bindings))
    } else {
        named_export_object(program, exported, &bindings)
    };
    let Some(object) = object else {
        if let Some(import) =
            sourced_reexport(program, exported).or_else(|| imported_reexport(program, exported))
        {
            return imported_project_options(&import, path, parent);
        }
        if shadows_star(program, exported) {
            return Ok(None);
        }
        for statement in &program.body {
            let Statement::ExportAllDeclaration(export) = statement else {
                continue;
            };
            if export.export_kind.is_type() || export.exported.is_some() {
                continue;
            }
            let binding = ImportBinding {
                source: crate::ast::js_literal(&export.source).into_owned(),
                imported: exported.to_string(),
            };
            if let Some(result) = imported_project_options(&binding, path, parent)? {
                return Ok(Some(result));
            }
        }
        return Ok(None);
    };
    let (mut local_seen, mut object_seen) = Default::default();
    let mut ctx = Ctx {
        is_test_object: false,
        source,
        bindings,
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver: parent.resolver,
        path,
        seen: parent.seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned,
    };
    project_options(object, &mut ctx).map(Some)
}
