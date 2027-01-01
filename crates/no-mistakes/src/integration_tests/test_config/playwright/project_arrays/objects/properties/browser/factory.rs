//! Project only storageState from use factories. Browser URL and selector
//! settings keep their own resolution and provenance.
use super::{shared, Ctx, Options};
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
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, CallExpression, ExportDefaultDeclarationKind,
    Expression, Function, FunctionBody, Program, ReturnStatement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;
use std::path::Path;

enum State {
    Inline,
    Path(String),
    Unknown,
}

pub(super) fn collect(
    calls: Vec<&CallExpression<'_>>,
    ctx: &mut Ctx<'_, '_>,
    options: &mut Options,
    in_module: bool,
) {
    if in_module {
        return ctx.with_module_scope(|scope| collect(calls, scope, options, false));
    }
    for call in calls {
        if !collect_call(call, ctx, options) {
            options.storage_state.unread_line = Some(super::byte_offset_to_line(
                ctx.source,
                call.span.start as usize,
            ));
        }
    }
}

fn collect_call(call: &CallExpression<'_>, ctx: &mut Ctx<'_, '_>, options: &mut Options) -> bool {
    if !call.arguments.is_empty() || call.optional {
        return false;
    }
    if let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) {
        if ctx.reassigned.contains(id.name.as_str()) {
            return false;
        }
    }
    let Ok(states) = calls::call_options(
        unwrap_ts_wrappers(&call.callee),
        ctx,
        expression,
        body,
        imported,
    ) else {
        return false;
    };
    let mut known = !states.is_empty();
    for state in states {
        match state {
            State::Path(path) => {
                options.storage_state.paths.insert(path);
            }
            State::Unknown => known = false,
            State::Inline => {}
        }
    }
    known
}

fn returned(value: &Expression<'_>, source: &str) -> State {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
        return State::Unknown;
    };
    // Only trust literal values here. A function-local name may shadow
    // a module binding and cannot be resolved in the caller's scope.
    let lookup = shared::property_lookup_literal_deep(
        object,
        "storageState",
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let shared::PropertyLookup::Value(value) = lookup else {
        return State::Unknown;
    };
    let value = unwrap_ts_wrappers(value);
    if matches!(value, Expression::ObjectExpression(_)) {
        State::Inline
    } else {
        shared::optional_string(value, source).map_or(State::Unknown, State::Path)
    }
}

struct Returns<'s> {
    source: &'s str,
    states: Vec<State>,
}

impl<'a> Visit<'a> for Returns<'_> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        self.states.push(
            statement
                .argument
                .as_ref()
                .map_or(State::Unknown, |v| returned(v, self.source)),
        );
    }
    // A callback's returns belong to a different call.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

fn body(body: &FunctionBody<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    let mut returns = Returns {
        source: ctx.source,
        states: Vec::new(),
    };
    returns.visit_function_body(body);
    Ok(returns.states)
}

fn arrow(f: &ArrowFunctionExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    match &f.body {
        ArrowFunctionBody::FunctionBody(block) => body(block, ctx),
        expr => Ok(vec![returned(expr.to_expression(), ctx.source)]),
    }
}

fn expression(value: &Expression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Vec<State>> {
    match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(f) => arrow(f, ctx),
        Expression::FunctionExpression(f) => f
            .body
            .as_deref()
            .map_or_else(|| Ok(vec![]), |b| body(b, ctx)),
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
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => f
                .body
                .as_deref()
                .map_or_else(|| Ok(vec![]), |b| body(b, ctx)),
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
