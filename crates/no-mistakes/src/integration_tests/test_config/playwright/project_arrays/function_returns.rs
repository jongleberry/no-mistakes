use super::{expression_options, shared, Ctx, Expression, FunctionBody, Options, Statement};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::is_static_initializer;
use crate::integration_tests::test_config::shared_project_arrays::{
    body_written_locals, ModuleScope,
};
use anyhow::Result;
use oxc_ast::ast::BindingPattern;
use std::collections::BTreeSet;

mod fresh_literal;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub(super) fn body_return_options(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    Ok(returned_projects(body, ctx, |argument, ctx| {
        expression_options(argument, ctx).map(Some)
    })?
    .unwrap_or_default())
}

pub(super) fn returned_projects(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
    recover: impl FnOnce(&Expression<'_>, &mut Ctx<'_, '_>) -> Result<Option<Vec<Options>>>,
) -> Result<Option<Vec<Options>>> {
    let body_bindings = shared::function_body_bindings(body);
    let local_fns = local_function_names(body);
    let empty_outer = crate::integration_tests::test_config::shared_project_arrays::ExprMap::new();
    let scope = if ctx.module.is_some() {
        crate::integration_tests::test_config::shared_project_arrays::static_initializer::Scope::nested(
            &body_bindings,
            &empty_outer,
        )
    } else {
        crate::integration_tests::test_config::shared_project_arrays::static_initializer::Scope::from_context(
            &body_bindings,
            &ctx.bindings,
            &ctx.functions,
            &ctx.imports,
            &ctx.reassigned,
        )
    }
    .with_local_shadowed(&local_fns);
    let is_shadowed = |name: &str| {
        local_fns.contains(name)
            || body_bindings.contains_key(name)
            || ctx.bindings.contains_key(name)
            || ctx.functions.contains_key(name)
            || ctx.imports.contains_key(name)
    };
    let mut has_unsafe_effect = false;
    let mut has_safe_logging = false;
    for statement in &body.statements {
        let Statement::ReturnStatement(return_statement) = statement else {
            match statement {
                Statement::VariableDeclaration(declaration) => {
                    has_unsafe_effect |= declaration.declarations.iter().any(|binding| {
                        !matches!(binding.id, BindingPattern::BindingIdentifier(_))
                            || binding
                                .init
                                .as_ref()
                                .is_none_or(|init| !is_static_initializer(init, scope))
                    });
                }
                Statement::ExpressionStatement(stmt) => {
                    if ctx.module.is_none()
                        && fresh_literal::is_safe_console_log(&stmt.expression, scope, &is_shadowed)
                    {
                        has_safe_logging = true;
                    } else {
                        has_unsafe_effect = true;
                    }
                }
                Statement::FunctionDeclaration(_)
                | Statement::TSTypeAliasDeclaration(_)
                | Statement::TSInterfaceDeclaration(_)
                | Statement::EmptyStatement(_) => {}
                _ => has_unsafe_effect = true,
            }
            continue;
        };
        let Some(argument) = &return_statement.argument else {
            continue;
        };
        let declared = shared::declared_body_binding_names(body);
        let fresh = !has_unsafe_effect
            && has_safe_logging
            && fresh_literal::is_fresh_literal(argument, &is_shadowed);
        let recovered = if !local_fns.is_empty()
            && fresh_literal::references_local_name(argument, &body_bindings, &local_fns)
        {
            None
        } else if body_bindings.is_empty() && declared.is_empty() {
            recover(argument, ctx)?
        } else {
            let local_written = body_written_locals(body, &body_bindings);
            let mut bindings = ctx.bindings.clone();
            let mut imports = ctx.imports.clone();
            let mut reassigned = ctx.reassigned.clone();
            for name in &declared {
                bindings.remove(name);
                imports.remove(name);
                reassigned.remove(name);
            }
            bindings.extend(body_bindings);
            reassigned.extend(local_written);
            let mut scoped = Ctx {
                project_base: ctx.project_base.clone(),
                test_scope: Default::default(),
                source: ctx.source,
                bindings,
                module: Some(ctx.module.unwrap_or(ModuleScope {
                    bindings: &ctx.bindings,
                    imports: &ctx.imports,
                    reassigned: &ctx.reassigned,
                })),
                functions: ctx.functions.clone(),
                imports,
                resolver: ctx.resolver,
                path: ctx.path,
                seen: ctx.seen,
                local_seen: ctx.local_seen,
                object_seen: ctx.object_seen,
                reassigned,
            };
            recover(argument, &mut scoped)?
        };
        let Some(mut options) = recovered else {
            return Ok(None);
        };
        let absent = options
            .first()
            .is_some_and(|option| matches!(option.list_entry, super::Entry::Absent));
        if has_unsafe_effect || (has_safe_logging && (absent || !fresh)) {
            options.push(Options {
                list_entry: super::Entry::Unresolved(None),
                ..Default::default()
            });
        }
        return Ok(Some(options));
    }
    Ok(None)
}

fn local_function_names<'a>(body: &'a FunctionBody<'a>) -> BTreeSet<&'a str> {
    body.statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::FunctionDeclaration(func) => func.id.as_ref().map(|id| id.name.as_str()),
            _ => None,
        })
        .collect()
}
