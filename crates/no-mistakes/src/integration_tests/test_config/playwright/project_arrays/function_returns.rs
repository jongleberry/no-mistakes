use super::root_spreads::conditional::is_static_initializer;
use super::{expression_options, shared, Ctx, Expression, FunctionBody, Options, Statement};
use anyhow::Result;
use std::collections::BTreeSet;

pub(super) fn body_return_options(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let body_bindings = shared::function_body_bindings(body);
    if !body_bindings.is_empty() {
        let mut bindings = ctx.bindings.clone();
        bindings.extend(body_bindings);
        let mut local_seen = BTreeSet::new();
        let mut object_seen = BTreeSet::new();
        let mut scoped = Ctx {
            is_test_object: false,
            source: ctx.source,
            bindings,
            functions: ctx.functions.clone(),
            imports: ctx.imports.clone(),
            resolver: ctx.resolver,
            path: ctx.path,
            seen: ctx.seen,
            local_seen: &mut local_seen,
            object_seen: &mut object_seen,
        };
        return body_return_options_without_locals(body, &mut scoped);
    }
    body_return_options_without_locals(body, ctx)
}

fn body_return_options_without_locals(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    Ok(returned_projects(body, ctx, |argument, ctx| {
        expression_options(argument, ctx).map(Some)
    })?
    .unwrap_or_default())
}

pub(super) fn returned_projects<'a, 'r>(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'a, 'r>,
    recover: impl FnOnce(&Expression<'_>, &mut Ctx<'a, 'r>) -> Result<Option<Vec<Options>>>,
) -> Result<Option<Vec<Options>>> {
    let mut uncertain = false;
    for statement in &body.statements {
        let Statement::ReturnStatement(return_statement) = statement else {
            // A preceding statement can mutate the returned binding or exit
            // through a different branch. Keep known candidates as partial.
            uncertain |= match statement {
                Statement::VariableDeclaration(declaration) => {
                    declaration.declarations.iter().any(|binding| {
                        binding
                            .init
                            .as_ref()
                            .is_some_and(|init| !is_static_initializer(init, &ctx.bindings))
                    })
                }
                Statement::TSTypeAliasDeclaration(_)
                | Statement::TSInterfaceDeclaration(_)
                | Statement::EmptyStatement(_) => false,
                _ => true,
            };
            continue;
        };
        let Some(argument) = &return_statement.argument else {
            continue;
        };
        let Some(mut options) = recover(argument, ctx)? else {
            return Ok(None);
        };
        if uncertain {
            options.push(Options {
                list_entry: super::Entry::Unresolved,
                ..Default::default()
            });
        }
        return Ok(Some(options));
    }
    Ok(None)
}
