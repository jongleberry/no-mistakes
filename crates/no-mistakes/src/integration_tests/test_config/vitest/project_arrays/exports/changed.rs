//! A module can change a list of projects after its first value: `projects.push({ ... })`.
use super::super::function_returns::unresolved_entry;
use super::super::{objects, with_program_ctx, Ctx, ImportBinding, Options};
use crate::integration_tests::runner_config::{read_request_source, with_program};
use anyhow::Result;
use oxc_ast::ast::{Program, StaticMemberExpression};
use std::path::Path;

/// Adds an unread entry when the module changes what it exports by this name.
pub(in super::super) fn add_changed_entry<'a>(
    options: &mut Vec<Options>,
    (program, source): (&'a Program<'a>, &'a str),
    path: &Path,
    (exported, member): (&str, Option<&str>),
    ctx: &Ctx<'_, '_>,
) -> Result<()> {
    let changed = with_program_ctx(program, source, path, ctx.resolver, |ctx| {
        Ok(objects::changes_export(program, exported, member, ctx))
    })?;
    if changed {
        options.push(unresolved_entry());
    }
    Ok(())
}

/// The same for a member of an imported object, as in `projects: shared.projects`.
pub(in super::super) fn add_changed_member(
    options: &mut Vec<Options>,
    member: &StaticMemberExpression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Result<()> {
    let object = member.object.get_identifier_reference();
    let import = object.and_then(|object| ctx.imports.get(object.name.as_str()));
    // The member of a namespace is an export, which has its own reader.
    let Some(ImportBinding { source, imported }) = import.filter(|item| item.imported != "*")
    else {
        return Ok(());
    };
    let Some(path) = ctx.resolver.resolve(source, ctx.path) else {
        options.push(unresolved_entry());
        return Ok(());
    };
    let Ok(source) = read_request_source(&path) else {
        return Ok(());
    };
    let target = (imported.as_str(), Some(member.property.name.as_str()));
    with_program(&path, &source, |program, source| {
        add_changed_entry(options, (program, source), &path, target, ctx)
    })?
}
