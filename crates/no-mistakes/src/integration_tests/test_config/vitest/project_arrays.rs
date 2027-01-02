use super::{shared, Options};
use crate::ast::js_literal;
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, FunctionBody, Program, Statement,
};
use std::collections::BTreeSet;
use std::path::Path;

mod calls {
    use super::{body_return_options, helper_expression_options, imported_options, Ctx, Options};
    use anyhow::Result;
    use oxc_ast::ast::Expression;

    pub(super) fn call_options(
        callee: &Expression<'_>,
        ctx: &mut Ctx<'_, '_>,
    ) -> Result<Vec<Options>> {
        crate::integration_tests::test_config::shared_project_arrays::calls::call_options(
            callee,
            ctx,
            helper_expression_options,
            body_return_options,
            imported_options,
        )
    }
}
mod config_module;
pub(super) use config_module::unread_config;
mod exports;
mod expression_options;
mod function_returns;
pub(in crate::integration_tests::test_config::vitest) mod imports;
use crate::integration_tests::test_config::shared_project_arrays::members;
mod objects;
pub(super) use objects::config_root::{config_root, is_undefined, node_function};
pub(in crate::integration_tests::test_config) use objects::{
    WorkersPluginInputs, WorkersPoolInputs,
};
mod project_entries;
mod root_config;
mod root_spreads;
mod string_projects;

use crate::integration_tests::test_config::shared_project_arrays::top_level_function_bodies;
use crate::integration_tests::test_config::shared_project_arrays::{Context as Ctx, ExprMap};
use expression_options::{expression_options, helper_expression_options, imported_options};
use function_returns::body_return_options;
pub(super) use function_returns::{
    finish_project_options, line_for_offset, workspace_project_line,
};
use imports::{direct_literal_require_binding, import_bindings, ImportBinding};
use project_entries::{
    flattened_project_elements, global_excluded_string_projects, selected_string_project_paths,
    selected_string_project_roots,
};
pub(super) use root_config::root_config;
pub(crate) use string_projects::is_vitest_project_config;
pub(in crate::integration_tests::test_config::vitest) use string_projects::{
    parse_string_project_with_resolver, string_project_paths_with_resolver,
    string_project_roots_with_resolver,
};
use string_projects::{string_project_options_for_paths, string_project_paths};

pub(super) fn with_program_ctx<'a, T>(
    program: &'a Program<'a>,
    source: &'a str,
    path: &Path,
    resolver: &dyn ImportResolution,
    run: impl FnOnce(&mut Ctx<'a, '_>) -> Result<T>,
) -> Result<T> {
    let mut seen = BTreeSet::new();
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        project_base: None,
        test_scope: Default::default(),
        source,
        bindings: shared::top_level_object_bindings(program),
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver,
        path,
        seen: &mut seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned: shared::reassigned_program_names(program),
    };
    run(&mut ctx)
}

/// A `vitest.workspace.*` or `vitest.projects.*` file exports projects directly, rather than nesting
/// them below `test.projects`. Reuse the ordinary project-array interpreter so
/// imports, cycles, visible-universe filtering, and ordering remain identical.
pub(super) fn workspace_options(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    mapped: Option<&Path>,
    resolver: &dyn ImportResolution,
) -> Result<(Vec<Options>, bool)> {
    with_program_ctx(program, source, path, resolver, |ctx| {
        ctx.project_base = mapped.map(Into::into);
        let mut projects = exports::workspace_default_options(program, ctx)?;
        config_module::settle_workspace(program, &mut projects, ctx);
        Ok(finish_project_options(projects))
    })
}

pub(super) fn array_options(
    projects: &ArrayExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let elements = flattened_project_elements(projects, ctx);
    // Collect exclusions before parsing referenced configs so negation is order-independent.
    let string_paths = selected_string_project_paths(&elements, ctx);
    let string_roots = selected_string_project_roots(&elements, ctx);
    let global_exclusions = global_excluded_string_projects(&elements, ctx);
    let mut excluded_paths = string_paths.excluded.clone();
    excluded_paths.extend(global_exclusions.paths);
    let mut excluded_roots = string_roots.excluded.clone();
    excluded_roots.extend(global_exclusions.roots);
    let mut parsed_string_paths = BTreeSet::new();
    let mut parsed_string_roots = BTreeSet::new();
    let mut options = Vec::new();
    for element in elements {
        match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                // Sibling projects share a path. Deduplicate only across references.
                let mut spread_paths = BTreeSet::new();
                for option in expression_options(&spread.argument, ctx)? {
                    if option.standalone_config
                        && option.standalone_config_path.is_none()
                        && option
                            .root
                            .as_deref()
                            .is_some_and(|root| excluded_roots.contains(root))
                    {
                        continue;
                    }
                    let Some(path) = option.standalone_config_path.as_ref() else {
                        options.push(option);
                        continue;
                    };
                    if !excluded_paths.contains(path) && !parsed_string_paths.contains(path) {
                        spread_paths.insert(path.clone());
                        options.push(option);
                    }
                }
                parsed_string_paths.extend(spread_paths);
            }
            _ => {
                if let Some(expression) = element.as_expression() {
                    if let Expression::StringLiteral(project_config) =
                        unwrap_ts_wrappers(expression)
                    {
                        for path in string_project_paths(js_literal(project_config).as_ref(), ctx) {
                            if string_paths.included.contains(&path)
                                && !excluded_paths.contains(&path)
                                && parsed_string_paths.insert(path.clone())
                            {
                                options.extend(string_project_options_for_paths(
                                    std::iter::once(path),
                                    ctx,
                                )?);
                            }
                        }
                        for root in string_projects::string_project_roots(
                            js_literal(project_config).as_ref().trim_start_matches('!'),
                            ctx,
                        ) {
                            if string_roots.included.contains(&root)
                                && !excluded_roots.contains(&root)
                                && parsed_string_roots.insert(root.clone())
                            {
                                options.push(Options {
                                    root: Some(root),
                                    // Folder strings use independent Vitest defaults.
                                    standalone_config: true,
                                    ..Options::default()
                                });
                            }
                        }
                        continue;
                    }
                    if direct_literal_require_binding(expression).is_some() {
                        options.extend(expression_options(expression, ctx)?);
                    } else if !shared::is_array_expression_reference(expression, &ctx.bindings) {
                        options.push(config_module::project_entry(expression, ctx)?);
                    }
                }
            }
        }
    }
    Ok(options)
}
