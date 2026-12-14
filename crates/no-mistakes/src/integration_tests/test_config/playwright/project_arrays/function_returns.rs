use super::root_spreads::conditional::is_static_initializer;
use super::{
    expression_options, shared, Ctx, ExprMap, Expression, FunctionBody, Options, Statement,
};
use crate::integration_tests::test_config::shared_project_arrays::{
    body_written_locals, ModuleScope,
};
use anyhow::Result;
use oxc_ast::ast::BindingPattern;
use std::borrow::Cow;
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
    let outer_bindings = outer_bindings_excluding(&ctx.bindings, &local_fns);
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
                            || binding.init.as_ref().is_none_or(|init| {
                                !is_static_initializer(
                                    init,
                                    &body_bindings,
                                    outer_bindings.as_ref(),
                                )
                            })
                    });
                }
                Statement::ExpressionStatement(stmt) => {
                    if fresh_literal::is_safe_console_log(
                        &stmt.expression,
                        &body_bindings,
                        outer_bindings.as_ref(),
                        &is_shadowed,
                    ) {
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
        let recovered = if body_bindings.is_empty() && declared.is_empty() && local_fns.is_empty() {
            recover(argument, ctx)?
        } else {
            let local_written = body_written_locals(body, &body_bindings);
            let mut bindings = outer_bindings.into_owned();
            let mut functions = ctx.functions.clone();
            let mut imports = ctx.imports.clone();
            let mut reassigned = ctx.reassigned.clone();
            for name in &declared {
                bindings.remove(name);
                imports.remove(name);
                reassigned.remove(name);
            }
            for name in &local_fns {
                functions.remove(*name);
                imports.remove(*name);
            }
            bindings.extend(body_bindings);
            reassigned.extend(local_written);
            let (mut local_seen, mut object_seen) = (BTreeSet::new(), BTreeSet::new());
            let mut scoped = Ctx {
                is_test_object: false,
                source: ctx.source,
                bindings,
                module: Some(ctx.module.unwrap_or(ModuleScope {
                    bindings: &ctx.bindings,
                    reassigned: &ctx.reassigned,
                })),
                functions,
                imports,
                resolver: ctx.resolver,
                path: ctx.path,
                seen: ctx.seen,
                local_seen: &mut local_seen,
                object_seen: &mut object_seen,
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
                list_entry: super::Entry::Unresolved,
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

fn outer_bindings_excluding<'a, 'b>(
    bindings: &'b ExprMap<'a>,
    excluded: &BTreeSet<&str>,
) -> Cow<'b, ExprMap<'a>> {
    if excluded.is_empty() {
        return Cow::Borrowed(bindings);
    }
    let mut filtered = bindings.clone();
    filtered.retain(|name, _| !excluded.contains(name.as_str()));
    Cow::Owned(filtered)
}
