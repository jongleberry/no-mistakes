//! Project only storageState from use factories. Browser URL and selector
//! settings keep their own resolution and provenance.
use super::storage::WrittenCalls;
use super::{BrowserSetting, Ctx, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::{
    playwright::project_arrays::{import_bindings, objects::expression_object},
    shared_project_arrays::{
        calls,
        declarations::DeclarationOps,
        export_scan::{self, ExportScanOps},
        with_imported_context, ImportBinding,
    },
};
use anyhow::Result;
use oxc_ast::ast::{CallExpression, ExportDefaultDeclarationKind, Expression, Program};
use returns::{arrow, body, mark_uncertain, State};
use std::path::Path;

mod returns;

enum CallOutcome {
    CertainPath(String),
    Known,
    Unknown,
}

pub(super) fn collect(
    written: WrittenCalls<'_>,
    ctx: &mut Ctx<'_, '_>,
    options: &mut Options,
    in_module: bool,
) {
    if in_module {
        return ctx.with_module_scope(|scope| collect(written, scope, options, false));
    }
    let unconditional_start = written.unconditional.map(|call| call.span.start);
    for call in written.calls {
        match collect_call(call, ctx, options) {
            CallOutcome::CertainPath(path) if unconditional_start == Some(call.span.start) => {
                options
                    .storage_state
                    .set(BrowserSetting::Override(Some(path)));
                return;
            }
            CallOutcome::CertainPath(_) | CallOutcome::Known => {}
            CallOutcome::Unknown => {
                options.storage_state.unread_line = Some(super::byte_offset_to_line(
                    ctx.source,
                    call.span.start as usize,
                ));
            }
        }
    }
}

fn collect_call(
    call: &CallExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    options: &mut Options,
) -> CallOutcome {
    if !call.arguments.is_empty() || call.optional {
        return CallOutcome::Unknown;
    }
    if let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) {
        if ctx.reassigned.contains(id.name.as_str()) {
            return CallOutcome::Unknown;
        }
    }
    let Ok(states) = calls::call_options(
        unwrap_ts_wrappers(&call.callee),
        ctx,
        expression,
        body,
        imported,
    ) else {
        return CallOutcome::Unknown;
    };
    if states.is_empty() {
        return CallOutcome::Unknown;
    }
    let mut known = true;
    let mut certain_path: Option<Option<&str>> = None;
    for state in &states {
        match state {
            State::Path(path) => {
                options.storage_state.paths.insert(path.clone());
                certain_path = match certain_path {
                    None => Some(Some(path.as_str())),
                    Some(Some(prev)) if prev == path => Some(Some(prev)),
                    _ => Some(None),
                };
            }
            State::UncertainPath(path) => {
                options.storage_state.paths.insert(path.clone());
                certain_path = Some(None);
            }
            State::Unknown => {
                known = false;
                certain_path = Some(None);
            }
            State::Inline => {
                certain_path = Some(None);
            }
        }
    }
    if !known {
        CallOutcome::Unknown
    } else if let Some(Some(path)) = certain_path {
        CallOutcome::CertainPath(path.to_string())
    } else {
        CallOutcome::Known
    }
}

fn expression(value: &Expression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(f) => arrow(f, ctx),
        Expression::FunctionExpression(f) => f.body.as_deref().map_or_else(
            || Ok(vec![]),
            |b| {
                let states = body(b, ctx)?;
                Ok(if f.r#async || f.generator {
                    mark_uncertain(states)
                } else {
                    states
                })
            },
        ),
        _ => Ok(vec![]),
    }
}

fn imported(import: &ImportBinding, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    with_imported_context(import, ctx.path, ctx, |program, source, path, parent| {
        Ok(exported(program, source, path, parent, &import.imported)?.unwrap_or_default())
    })
}

fn exported(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
) -> Result<Option<Vec<State>>> {
    let ops = ExportScanOps {
        declarations: DeclarationOps {
            expression_options: expression,
            body_options: body,
            imported_options: imported,
            expression_object,
        },
        import_bindings,
        default_options: |export, ctx| match export {
            ExportDefaultDeclarationKind::ArrowFunctionExpression(f) => arrow(f, ctx),
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => f.body.as_deref().map_or_else(
                || Ok(vec![]),
                |b| {
                    let states = body(b, ctx)?;
                    Ok(if f.r#async || f.generator {
                        mark_uncertain(states)
                    } else {
                        states
                    })
                },
            ),
            ExportDefaultDeclarationKind::Identifier(id) => {
                let name = id.name.as_str();
                if let Some(value) = ctx.bindings.get(name).copied() {
                    expression(value, ctx)
                } else if let Some(block) = ctx.functions.get(name).copied() {
                    body(block, ctx)
                } else {
                    Ok(vec![])
                }
            }
            _ => Ok(vec![]),
        },
        commonjs_options: |_, _, _, _| None,
        preserve_test_scope: false,
        exclude_written_objects: true,
    };
    export_scan::exported_options_lookup(program, source, path, ctx, name, &ops, exported)
}
