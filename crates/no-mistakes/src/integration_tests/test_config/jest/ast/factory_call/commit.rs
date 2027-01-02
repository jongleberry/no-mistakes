use super::super::spreads::Scope;
use super::super::{apply_object_properties, shared, JestRawOptions};
use super::eval::ParamValue;
use super::function::Param;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Argument, CallExpression, Expression, UnaryOperator};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn bind_params<'a>(
    params_def: &[Param<'a>],
    call_args: &[&'a Expression<'a>],
    site_bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> BTreeMap<&'a str, ParamValue<'a>> {
    params_def
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let arg = call_args
                .get(i)
                .copied()
                .filter(|expr| !is_undefined_arg(expr, site_bindings));
            let val = match (arg, p.default) {
                (Some(arg), _) => ParamValue::Site(arg),
                (None, Some(def)) => ParamValue::Target(def),
                (None, None) => ParamValue::Omitted,
            };
            (p.name, val)
        })
        .collect()
}

pub(super) fn is_undefined_arg(
    expr: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => id.name == "undefined" && !bindings.contains_key("undefined"),
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::Void,
        _ => false,
    }
}

pub(super) fn apply_fallback_args(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<()> {
    for arg in &call.arguments {
        let items: Vec<&Expression<'_>> = match arg {
            Argument::SpreadElement(spread) => {
                match unwrap_ts_wrappers(shared::expression_value(&spread.argument, bindings)) {
                    Expression::ArrayExpression(arr) => arr
                        .elements
                        .iter()
                        .filter_map(|e| e.as_expression())
                        .collect(),
                    _ => Vec::new(),
                }
            }
            _ => arg.as_expression().into_iter().collect(),
        };
        for expr in items {
            if let Expression::ObjectExpression(obj) =
                unwrap_ts_wrappers(shared::expression_value(expr, bindings))
            {
                let mut arg_opts = JestRawOptions::default();
                apply_object_properties(
                    obj,
                    bindings,
                    source,
                    scope,
                    &mut BTreeSet::new(),
                    &mut arg_opts,
                )?;
                options
                    .transforms
                    .overlay(std::mem::take(&mut arg_opts.transforms));
                // An opaque factory may replace the supplied table or ignore list.
                options.transforms.unknown = true;
                options.transforms.ignore = None;
                options.add(arg_opts);
            }
        }
    }
    Ok(())
}

pub(super) fn commit_candidate(options: &mut JestRawOptions, candidate: JestRawOptions) {
    let JestRawOptions {
        display_name,
        test_environment,
        custom_export_conditions,
        transforms,
        root_dir,
        roots,
        test_match,
        test_match_has_dynamic,
        test_regex_has_dynamic,
        unread_mapper_patterns,
        module_extensions,
        callback_defaults,
        widen_for_plan,
        written_test_matches,
        test_match_lines,
        test_regex,
        test_path_ignore_patterns,
        setup_files,
        global_setup,
        explicit_setup_fields,
        imported_configs,
        mapper_unread,
        explicit_module_name_mapper,
        module_name_mapper,
        require_resolve_mappers,
        deadlines,
        projects,
        unread,
        roots_unread,
        partly_read,
        written: _, // Rules re-parse the whole config when needed.
    } = candidate;
    options.transforms.overlay(transforms);
    if display_name.is_some() {
        options.display_name = display_name;
    }
    if !test_environment.is_inherit() {
        options.test_environment = test_environment;
    }
    if !custom_export_conditions.is_inherit() {
        options.custom_export_conditions = custom_export_conditions;
    }
    if root_dir.is_some() {
        options.root_dir = root_dir;
    }
    if roots.is_some() {
        options.roots = roots;
    }
    if test_match.is_some() {
        options.test_match = test_match;
    }
    if test_regex.is_some() {
        options.test_regex = test_regex;
    }
    if test_path_ignore_patterns.is_some() {
        options.test_path_ignore_patterns = test_path_ignore_patterns;
    }
    if !matches!(
        module_extensions,
        no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions::Inherit
    ) {
        options.module_extensions = module_extensions;
    }
    options.callback_defaults |= callback_defaults;
    options.test_match_has_dynamic |= test_match_has_dynamic;
    options.test_regex_has_dynamic |= test_regex_has_dynamic;
    options.widen_for_plan |= widen_for_plan;
    options.written_test_matches.extend(written_test_matches);
    options.test_match_lines.extend(test_match_lines);
    if !explicit_setup_fields.is_empty() {
        options
            .setup_files
            .retain(|dep| !explicit_setup_fields.contains(&dep.field));
        options
            .global_setup
            .retain(|dep| !explicit_setup_fields.contains(&dep.field));
    }
    options.setup_files.extend(setup_files);
    options.global_setup.extend(global_setup);
    options.explicit_setup_fields.extend(explicit_setup_fields);
    options.imported_configs.extend(imported_configs);
    options.mapper_unread |= mapper_unread;
    if explicit_module_name_mapper || !module_name_mapper.is_empty() {
        options.explicit_module_name_mapper = true;
        options.module_name_mapper = module_name_mapper;
        options.require_resolve_mappers = require_resolve_mappers;
    }
    if unread_mapper_patterns.is_some() {
        options.unread_mapper_patterns = unread_mapper_patterns;
    }
    if deadlines.case.is_some() {
        options.deadlines.case = deadlines.case;
    }
    if deadlines.hook.is_some() {
        options.deadlines.hook = deadlines.hook;
    }
    if projects.is_some() {
        options.projects = projects;
    }
    options.unread.extend(unread);
    options.roots_unread |= roots_unread;
    options.partly_read |= partly_read;
}
