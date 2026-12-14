use super::root_spreads::conditional::is_static_initializer;
use super::{expression_options, shared, Ctx, Expression, FunctionBody, Options, Statement};
use crate::integration_tests::test_config::shared_project_arrays::{
    body_written_locals, ModuleScope,
};
use anyhow::Result;
use oxc_ast::ast::BindingPattern;
use std::collections::BTreeSet;

mod fresh_literal;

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
    let mut may_branch = false;
    let mut may_mutate = false;
    for statement in &body.statements {
        let Statement::ReturnStatement(return_statement) = statement else {
            // Track branching separately from straight-line side effects so a
            // self-contained fresh literal returned after logging stays complete.
            match statement {
                Statement::VariableDeclaration(declaration) => {
                    may_mutate |= declaration.declarations.iter().any(|binding| {
                        // Only simple names enter the factory binding map. Patterns
                        // can run getters, iterators, defaults or computed keys.
                        !matches!(binding.id, BindingPattern::BindingIdentifier(_))
                            || binding.init.as_ref().is_none_or(|init| {
                                !is_static_initializer(init, &body_bindings, &ctx.bindings)
                            })
                    });
                }
                Statement::ExpressionStatement(_) => may_mutate = true,
                Statement::FunctionDeclaration(_)
                | Statement::TSTypeAliasDeclaration(_)
                | Statement::TSInterfaceDeclaration(_)
                | Statement::EmptyStatement(_) => {}
                _ => may_branch = true,
            }
            continue;
        };
        let Some(argument) = &return_statement.argument else {
            continue;
        };
        let declared = shared::declared_body_binding_names(body);
        let fresh = !may_branch
            && may_mutate
            && fresh_literal::is_fresh_literal(argument, &|name| {
                body_bindings.contains_key(name)
                    || (!declared.contains(name)
                        && (ctx.bindings.contains_key(name)
                            || ctx.functions.contains_key(name)
                            || ctx.imports.contains_key(name)))
            });
        let recovered = if body_bindings.is_empty() && declared.is_empty() {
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
            let mut local_seen = BTreeSet::new();
            let mut object_seen = BTreeSet::new();
            let mut scoped = Ctx {
                is_test_object: false,
                source: ctx.source,
                bindings,
                module: Some(ctx.module.unwrap_or(ModuleScope {
                    bindings: &ctx.bindings,
                    reassigned: &ctx.reassigned,
                })),
                functions: ctx.functions.clone(),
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
        let uncertain = may_branch || (may_mutate && (absent || !fresh));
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
