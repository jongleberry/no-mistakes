use super::{
    expression_options, import_bindings, objects, shared, top_level_function_bodies, Ctx,
    ImportBinding, Options,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::{
    object_expr_has_getter, spread_has_getter,
};
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
mod calls;
mod exports;
mod imports;
mod members;
pub(in crate::integration_tests::test_config::vitest::project_arrays) use exports::{
    imported_reexport, named_export_object, sourced_reexport, star_barrel_sources,
};
use imports::imported_project_options;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Root,
    Test,
}

#[derive(Default)]
pub(super) struct ProjectList {
    pub(super) options: Vec<Options>,
    pub(super) explicit: bool,
}

pub(super) fn project_options(
    object: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<ProjectList>> {
    project_options_in(object, ctx, Scope::Root, false)
}

fn project_options_in(
    object: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    scope: Scope,
    from_spread: bool,
) -> Result<Option<ProjectList>> {
    let mut found: Option<ProjectList> = None;
    let mut getter_spread = from_spread && object_expr_has_getter(object, &ctx.bindings);
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.key.is_computed() && shared::property_key_name(&property.key).is_none()
                {
                    continue;
                }
                match shared::property_key_name(&property.key).as_deref() {
                    Some("test") if scope == Scope::Root => {
                        if let Some(test_object) =
                            objects::expression_object(&property.value, &ctx.bindings)
                        {
                            found = project_options_in(test_object, ctx, Scope::Test, false)?;
                        } else if let Some(projects) =
                            spread_project_options(&property.value, ctx, Scope::Test, false)?
                        {
                            found = Some(projects);
                        } else {
                            found = None;
                        }
                    }
                    Some("projects") if scope == Scope::Test => {
                        found = Some(ProjectList {
                            options: expression_options(&property.value, ctx)?,
                            explicit: true,
                        });
                    }
                    _ => {}
                }
            }
            ObjectPropertyKind::MethodProperty(_) => {}
            ObjectPropertyKind::SpreadProperty(spread) => {
                getter_spread |= spread_has_getter(&spread.argument, &ctx.bindings);
                if let Some(spread_list) =
                    spread_project_options(&spread.argument, ctx, scope, true)?
                {
                    if !spread_list.explicit {
                        found
                            .get_or_insert_with(ProjectList::default)
                            .options
                            .extend(spread_list.options);
                    } else if !spread_list.options.is_empty()
                        && spread_list
                            .options
                            .iter()
                            .all(|option| option.unresolved_entry)
                    {
                        let list = found.get_or_insert_with(ProjectList::default);
                        list.explicit = true;
                        list.options.extend(spread_list.options);
                    } else {
                        found = Some(spread_list);
                    }
                }
            }
        }
    }
    if getter_spread {
        found
            .get_or_insert_with(ProjectList::default)
            .options
            .push(super::function_returns::unresolved_entry());
    }
    Ok(found)
}

fn spread_project_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    scope: Scope,
    from_spread: bool,
) -> Result<Option<ProjectList>> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(expression) = ctx.bindings.get(name).copied() {
                if let Some(import) = ctx.module_require_import(name, expression) {
                    return ctx.with_module_scope(|module_ctx| {
                        imported_project_options(
                            &import,
                            module_ctx.path,
                            module_ctx,
                            scope,
                            from_spread,
                        )
                    });
                }
                let Some(object) = objects::expression_object(expression, &ctx.bindings) else {
                    return Ok(None);
                };
                let key = format!(
                    "root-spread-obj:{}:{}:{}",
                    name, object.span.start, object.span.end
                );
                if !ctx.object_seen.insert(key.clone()) {
                    return Ok(None);
                }
                let result = ctx.with_binding_scope(name, expression, |scope_ctx| {
                    project_options_in(object, scope_ctx, scope, from_spread)
                });
                ctx.object_seen.remove(&key);
                return result;
            }
            if let Some(import) = ctx.imports.get(name).cloned() {
                return imported_project_options(&import, ctx.path, ctx, scope, from_spread);
            }
            Ok(None)
        }
        Expression::StaticMemberExpression(member) => {
            namespace_member_project_options(member, ctx, scope, from_spread)
        }
        Expression::CallExpression(call) if call.arguments.is_empty() => {
            calls::call_project_options(&call.callee, ctx, scope, from_spread)
        }
        _ => Ok(None),
    }
}

fn namespace_member_project_options(
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    scope: Scope,
    from_spread: bool,
) -> Result<Option<ProjectList>> {
    let Expression::Identifier(object) = &member.object else {
        return Ok(None);
    };
    let Some(import) = ctx.imports.get(object.name.as_str()).cloned() else {
        return members::local_member_project_options(
            object.name.as_str(),
            member.property.name.as_str(),
            ctx,
            scope,
            from_spread,
        );
    };
    if import.imported != "*" {
        return members::imported_member_project_options(
            &import,
            member.property.name.as_str(),
            ctx.path,
            ctx,
            scope,
            from_spread,
        );
    }
    let binding = ImportBinding {
        source: import.source,
        imported: member.property.name.to_string(),
    };
    imported_project_options(&binding, ctx.path, ctx, scope, from_spread)
}
