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
        project_base: None,
        test_scope: Default::default(),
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
    let exported = crate::playwright::playwright_config::ast_nav::matcher_export(
        program,
        &ctx.bindings,
        |call| {
            call.arguments.len() == 1
                && deadline_binding::public_define_config(&call.callee, program, &ctx)
        },
    );
    let matchers_known = exported.is_some_and(|root| root.span == object.span);
    // Stable discovery bindings deliberately retain some written objects for
    // deadlines. They cannot prove a list, even through another identifier.
    ctx.bindings
        .retain(|name, _| !ctx.reassigned.contains(name));
    options.declaration_unproven = !known_list(object, &ctx.bindings);
    Ok((options, unproved_binding, !matchers_known))
}

fn known_list<'a>(root: &'a ObjectExpression<'a>, bindings: &super::ExprMap<'a>) -> bool {
    use crate::playwright::playwright_config::ast_nav::{lookup, Property};
    use oxc_ast::ast::{ArrayExpressionElement, Expression};
    let property = match lookup(root, bindings, "projects") {
        Property::Absent => return true,
        Property::Value(property, _) => property,
        _ => return false,
    };
    // Empty and absent entries disappear from the discovery projection, so
    // verify the list itself before relying on the recovered project names.
    let mut pending = vec![&property.value];
    let mut seen = BTreeSet::new();
    while let Some(value) = pending.pop() {
        let Expression::ArrayExpression(array) =
            shared::expression_value(value, bindings).get_inner_expression()
        else {
            return false;
        };
        if seen.insert(array.span.start) {
            pending.extend(array.elements.iter().filter_map(|element| match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                _ => None,
            }));
        }
    }
    true
}
