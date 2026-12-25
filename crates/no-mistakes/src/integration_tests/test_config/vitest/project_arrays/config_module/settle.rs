//! Compares the lists that were read with the statements that change them. A list can come
//! from an object of another module, and only the statements of that module tell.
use super::super::with_program_ctx;
use super::{Ctx, Options, Unstable};
use crate::integration_tests::runner_config::{read_request_source, with_program};
use oxc_ast::ast::Program;

pub(super) fn settle<'o>(
    parts: impl IntoIterator<Item = &'o mut Options>,
    unstable: &Unstable,
    ctx: &Ctx<'_, '_>,
) {
    for part in parts {
        part.settle_lists(ctx.path, |source| unstable.outdates(source));
        for module in part.imported_list_modules(ctx.path) {
            let Ok(source) = read_request_source(&module) else {
                continue;
            };
            let unstable = with_program(&module, &source, |program, source| {
                with_program_ctx(program, source, &module, ctx.resolver, |ctx| {
                    Ok(Unstable::of_module(program, ctx))
                })
            })
            .and_then(|unstable| unstable);
            // A listed config with another file extension was settled by its own reader.
            let Ok(unstable) = unstable else {
                continue;
            };
            part.settle_lists(&module, |source| unstable.outdates(source));
        }
    }
}

/// The same for the projects that a workspace file exports.
pub(in super::super) fn settle_workspace(
    program: &Program<'_>,
    projects: &mut [Options],
    ctx: &Ctx<'_, '_>,
) {
    settle(projects, &Unstable::of_module(program, ctx), ctx);
}
