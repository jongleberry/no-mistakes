//! Merges `Object.assign(...)` arguments left-to-right into `JestRawOptions`.

use super::spreads::Scope;
use super::{apply_object_properties, setup, shared, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::Result;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

/// Whether `expression` is a direct `Object.assign(...)` call.
pub(super) fn as_object_assign<'a>(
    expression: &'a Expression<'a>,
) -> Option<&'a CallExpression<'a>> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    let Expression::StaticMemberExpression(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    (callee.object.is_specific_id("Object") && callee.property.name == "assign").then_some(call)
}

/// Merge every argument of `Object.assign(...)` left-to-right into `options`.
pub(super) fn apply_object_assign(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    seen_spreads: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<()> {
    for argument in &call.arguments {
        let Some(expr) = argument.as_expression() else {
            mark_unresolved(
                source,
                argument.span().start,
                expr_placeholder(call),
                scope,
                options,
            );
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        if let Some(nested) = as_object_assign(resolved) {
            apply_object_assign(nested, bindings, source, scope, seen_spreads, options)?;
        } else if let Expression::ObjectExpression(object) = resolved {
            apply_object_properties(object, bindings, source, scope, seen_spreads, options)?;
        } else if scope.apply_import(expr, options)? {
            continue;
        } else {
            let line = line_number(source, expr.span().start) as u32;
            record_unresolved_jest_config(scope.path, line);
            options.test_match_has_dynamic = true;
            options.partly_read = true;
            setup::add(options, setup::unread(None, source, expr, scope.path, line));
        }
    }
    Ok(())
}

/// Parse an exported `Object.assign(...)` call expression when present.
pub(super) fn parse_exported_assign(
    program: &oxc_ast::ast::Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Option<JestRawOptions>> {
    let Some(exported) = super::factory::exported_expression(program) else {
        return Ok(None);
    };
    let resolved = shared::expression_value(exported, bindings);
    let Some(call) = as_object_assign(resolved) else {
        return Ok(None);
    };
    let mut options = JestRawOptions::default();
    apply_object_assign(
        call,
        bindings,
        source,
        scope,
        &mut BTreeSet::new(),
        &mut options,
    )?;
    Ok(Some(options))
}

fn expr_placeholder<'a>(call: &'a CallExpression<'a>) -> &'a Expression<'a> {
    &call.callee
}

fn mark_unresolved(
    source: &str,
    offset: u32,
    expr: &Expression<'_>,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) {
    let line = line_number(source, offset) as u32;
    record_unresolved_jest_config(scope.path, line);
    options.test_match_has_dynamic = true;
    options.partly_read = true;
    setup::add(options, setup::unread(None, source, expr, scope.path, line));
}
