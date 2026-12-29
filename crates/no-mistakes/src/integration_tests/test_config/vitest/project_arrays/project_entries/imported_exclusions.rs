use self::exports::{exported_expression, exported_function_body, reexported_imports};
use super::super::{
    direct_literal_require_binding, import_bindings, shared,
    string_projects::{string_project_paths, string_project_roots},
    top_level_function_bodies, Ctx, ImportBinding,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::vitest::project_arrays::exports::commonjs::commonjs_reexport;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::PathBuf;

mod calls;
mod exports;

pub(in crate::integration_tests::test_config::vitest::project_arrays) struct GlobalStringProjectExclusions
{
    pub(in crate::integration_tests::test_config::vitest::project_arrays) paths: BTreeSet<PathBuf>,
    pub(in crate::integration_tests::test_config::vitest::project_arrays) roots: BTreeSet<PathBuf>,
}

/// Collect negated config strings through the same static array forms that
/// project entries accept. This prepass happens before any config is parsed,
/// so a negation nested in an imported/spread array applies to an outer
/// positive entry as well as to entries in that imported array.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn global_excluded_string_projects(
    elements: &[&ArrayExpressionElement<'_>],
    ctx: &mut Ctx<'_, '_>,
) -> GlobalStringProjectExclusions {
    let mut excluded = GlobalStringProjectExclusions {
        paths: BTreeSet::new(),
        roots: BTreeSet::new(),
    };
    for element in elements {
        extend_global_exclusions(element, ctx, &mut excluded);
    }
    excluded
}

pub(super) fn extend_global_exclusions(
    element: &ArrayExpressionElement<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    let Some(expression) = element.as_expression() else {
        let ArrayExpressionElement::SpreadElement(spread) = element else {
            return;
        };
        extend_expression_exclusions(&spread.argument, ctx, excluded);
        return;
    };
    let Expression::StringLiteral(project_config) = unwrap_ts_wrappers(expression) else {
        extend_expression_exclusions(expression, ctx, excluded);
        return;
    };
    let project_config = crate::ast::js_literal(project_config);
    let Some(specifier) = project_config.strip_prefix('!') else {
        return;
    };
    excluded.paths.extend(string_project_paths(specifier, ctx));
    excluded.roots.extend(string_project_roots(specifier, ctx));
}

pub(super) fn extend_expression_exclusions(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    match unwrap_ts_wrappers(expression) {
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                extend_global_exclusions(element, ctx, excluded);
            }
        }
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(binding) = ctx.bindings.get(name).copied() {
                if let Some(import) = ctx.module_require_import(name, binding) {
                    let key = format!("excl-import:{name}");
                    if ctx.local_seen.insert(key.clone()) {
                        ctx.with_module_scope(|m| extend_imported_exclusions(&import, m, excluded));
                        ctx.local_seen.remove(&key);
                    }
                    return;
                }
                let s = binding.span();
                let key = format!("excl-binding:{}:{}:{}", name, s.start, s.end);
                if ctx.local_seen.insert(key.clone()) {
                    ctx.with_binding_scope(name, binding, |s| {
                        extend_expression_exclusions(binding, s, excluded);
                    });
                    ctx.local_seen.remove(&key);
                }
            } else if let Some(import) = ctx.imports.get(name).cloned() {
                let key = format!("excl-import:{name}");
                if ctx.local_seen.insert(key.clone()) {
                    extend_imported_exclusions(&import, ctx, excluded);
                    ctx.local_seen.remove(&key);
                }
            }
        }
        Expression::CallExpression(call) => {
            if let Some(import) = direct_literal_require_binding(expression) {
                extend_imported_exclusions(&import, ctx, excluded);
            } else if call.arguments.is_empty() {
                calls::extend_call_exclusions(&call.callee, ctx, excluded);
            }
        }
        _ => {}
    }
}

fn with_imported_exclusion_ctx(
    import: &ImportBinding,
    parent: &mut Ctx<'_, '_>,
    run: impl FnOnce(&oxc_ast::ast::Program<'_>, &mut Ctx<'_, '_>),
) {
    let Some(path) = parent.resolver.resolve(&import.source, parent.path) else {
        return;
    };
    if !parent.seen.insert(path.clone()) {
        return;
    }
    let _ = read_request_source(&path).and_then(|source| {
        with_program(&path, &source, |program, source| {
            let mut local_seen = BTreeSet::new();
            let mut object_seen = BTreeSet::new();
            let mut ctx = Ctx {
                project_base: parent.project_base.clone(),
                test_scope: parent.test_scope,
                source,
                bindings: shared::top_level_object_bindings(program),
                module: None,
                functions: top_level_function_bodies(program),
                imports: import_bindings(program),
                resolver: parent.resolver,
                path: &path,
                seen: parent.seen,
                local_seen: &mut local_seen,
                object_seen: &mut object_seen,
                reassigned: shared::reassigned_program_names(program),
            };
            run(program, &mut ctx);
        })
    });
    parent.seen.remove(&path);
}

fn extend_imported_exclusions(
    import: &ImportBinding,
    parent: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    with_imported_exclusion_ctx(import, parent, |program, ctx| {
        if let Some(expr) = exported_expression(program, &ctx.bindings, &import.imported) {
            extend_expression_exclusions(expr, ctx, excluded);
        } else if let Some(reexport) = commonjs_reexport(program, &import.imported) {
            extend_imported_exclusions(&reexport, ctx, excluded);
        } else {
            for reexport in reexported_imports(program, &import.imported) {
                extend_imported_exclusions(&reexport, ctx, excluded);
            }
        }
    });
}

pub(super) fn extend_imported_call_exclusions(
    import: &ImportBinding,
    parent: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    with_imported_exclusion_ctx(import, parent, |program, ctx| {
        if let Some(expr) = exported_expression(program, &ctx.bindings, &import.imported) {
            calls::extend_callable_exclusions(expr, ctx, excluded);
        } else if let Some(function) = exported_function_body(program, &import.imported) {
            calls::extend_function_body_exclusions(function, ctx, excluded);
        } else {
            for reexport in reexported_imports(program, &import.imported) {
                extend_imported_call_exclusions(&reexport, ctx, excluded);
            }
        }
    });
}
