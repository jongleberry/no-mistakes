use super::{import_bindings, objects, shared, top_level_function_bodies, Ctx, Options};
use crate::codebase::ts_resolver::ImportResolution;
use anyhow::Result;
use oxc_ast::ast::{ObjectExpression, Program};
use std::collections::BTreeSet;
use std::path::Path;

mod deadline_binding;

pub(in crate::integration_tests::test_config::playwright) fn root_options(
    program: &Program<'_>,
    object: &ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
) -> Result<(Options, bool, bool)> {
    root_options_inner(program, object, source, path, resolver, false)
}

pub(in crate::integration_tests::test_config::playwright) fn root_options_inner(
    program: &Program<'_>,
    object: &ObjectExpression<'_>,
    source: &str,
    path: &Path,
    resolver: &dyn ImportResolution,
    graph: bool,
) -> Result<(Options, bool, bool)> {
    let mut seen = BTreeSet::new();
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let bindings = super::stable_bindings(program, path, graph);
    let reassigned =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program,
            &shared::top_level_object_bindings(program),
        );
    let mut ctx = Ctx {
        is_test_object: false,
        source,
        bindings,
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver,
        path,
        seen: &mut seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned,
    };
    let mut options = objects::project_object_options(object, &mut ctx)?;
    if graph {
        // An unreadable root directory only affects projects inheriting it.
        options.directory_unknown |= options.directory_error.is_some();
        return Ok((options, false, false));
    }
    let unproved_binding = !deadline_binding::direct_root(program, &ctx);
    if unproved_binding {
        crate::integration_tests::test_config::deadlines::unproved_case(
            &mut options.deadlines,
            path,
            oxc_span::GetSpan::span(object),
        );
    }
    // Deadline provenance requires an inline literal. Matchers also survive
    // stable aliases and CommonJS exports of the same recovered object.
    let exported =
        crate::playwright::playwright_config::export_value(program, &ctx.bindings, |call| {
            call.arguments.len() == 1
                && deadline_binding::public_define_config(&call.callee, program, &ctx)
        });
    let matchers_known = matches!(
        exported,
        Some((oxc_ast::ast::Expression::ObjectExpression(root), false)) if root.span == object.span
    );
    Ok((options, unproved_binding, !matchers_known))
}
