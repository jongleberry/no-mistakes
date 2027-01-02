//! Merges `Object.assign(...)` arguments left-to-right into `JestRawOptions`.

use super::spreads::Scope;
use super::{apply_object_properties, factory_call, setup, shared, JestRawOptions};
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
    apply_assign_args(
        call.arguments.iter(),
        &call.callee,
        bindings,
        source,
        scope,
        seen_spreads,
        options,
    )
}

/// If `expr` is `Object.assign(target, ...sources)` targeting `names`, merge its sources and return its span start.
pub(super) fn try_apply_object_assign_stmt(
    expr: &Expression<'_>,
    names: &BTreeSet<String>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<Option<u32>> {
    let Some(call) = as_object_assign(expr) else {
        return Ok(None);
    };
    let targets_config = call
        .arguments
        .first()
        .and_then(|first| first.as_expression())
        .is_some_and(|target| super::assignments::is_config(target, names));
    if targets_config {
        apply_object_assign_sources(call, bindings, source, scope, &mut BTreeSet::new(), options)?;
        return Ok(Some(call.span.start));
    }
    Ok(None)
}

/// Merge source arguments (`[1..]`) of `Object.assign(target, ...sources)` into `options`.
pub(super) fn apply_object_assign_sources(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    seen_spreads: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<()> {
    apply_assign_args(
        call.arguments.iter().skip(1),
        &call.callee,
        bindings,
        source,
        scope,
        seen_spreads,
        options,
    )
}

fn apply_assign_args<'a>(
    arguments: impl Iterator<Item = &'a oxc_ast::ast::Argument<'a>>,
    callee: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    seen_spreads: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<()> {
    for argument in arguments {
        let Some(expr) = argument.as_expression() else {
            mark_unresolved(source, argument.span().start, callee, scope, options);
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        if let Some(nested) = as_object_assign(resolved) {
            apply_object_assign(nested, bindings, source, scope, seen_spreads, options)?;
        } else if let Expression::ObjectExpression(object) = resolved {
            apply_object_properties(object, bindings, source, scope, seen_spreads, options)?;
        } else if factory_call::try_apply_factory_call(resolved, bindings, source, scope, options)?
        {
            continue;
        } else if !scope.apply_import(expr, options)? {
            mark_unresolved(source, expr.span().start, expr, scope, options);
        }
    }
    Ok(())
}

/// Parse an exported `Object.assign(...)` call expression directly into `options`.
pub(super) fn apply_exported_assign(
    program: &oxc_ast::ast::Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let Some(exported) = super::factory::exported_expression(program) else {
        return Ok(false);
    };
    let resolved = shared::expression_value(exported, bindings);
    let Some(call) = as_object_assign(resolved) else {
        return Ok(false);
    };
    apply_object_assign(call, bindings, source, scope, &mut BTreeSet::new(), options)?;
    Ok(true)
}

/// Parse an exported `Object.assign(...)` call expression when present.
pub(super) fn parse_exported_assign(
    program: &oxc_ast::ast::Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Option<JestRawOptions>> {
    let mut options = JestRawOptions::default();
    if apply_exported_assign(program, bindings, source, scope, &mut options)? {
        Ok(Some(options))
    } else {
        Ok(None)
    }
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
    super::environment::opaque_may_override(source, offset, scope.path, options);
    options.test_match_has_dynamic = true;
    options.partly_read = true;
    setup::add(options, setup::unread(None, source, expr, scope.path, line));
}
