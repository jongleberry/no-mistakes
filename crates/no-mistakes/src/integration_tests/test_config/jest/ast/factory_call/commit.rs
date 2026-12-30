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
                apply_object_properties(
                    obj,
                    bindings,
                    source,
                    scope,
                    &mut BTreeSet::new(),
                    options,
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn commit_candidate(options: &mut JestRawOptions, candidate: JestRawOptions) {
    if candidate.display_name.is_some() {
        options.display_name = candidate.display_name;
    }
    if candidate.root_dir.is_some() {
        options.root_dir = candidate.root_dir;
    }
    if candidate.roots.is_some() {
        options.roots = candidate.roots;
    }
    if candidate.test_match.is_some() {
        options.test_match = candidate.test_match;
    }
    if candidate.test_regex.is_some() {
        options.test_regex = candidate.test_regex;
    }
    if candidate.test_path_ignore_patterns.is_some() {
        options.test_path_ignore_patterns = candidate.test_path_ignore_patterns;
    }
    options.test_match_has_dynamic |= candidate.test_match_has_dynamic;
    options.test_regex_has_dynamic |= candidate.test_regex_has_dynamic;
    options.widen_for_plan |= candidate.widen_for_plan;
    options
        .written_test_matches
        .extend(candidate.written_test_matches);
    options.test_match_lines.extend(candidate.test_match_lines);
    options.setup_files.extend(candidate.setup_files);
    options.global_setup.extend(candidate.global_setup);
    options
        .explicit_setup_fields
        .extend(candidate.explicit_setup_fields);
    options.imported_configs.extend(candidate.imported_configs);
    options.mapper_unread |= candidate.mapper_unread;
    if candidate.explicit_module_name_mapper || !candidate.module_name_mapper.is_empty() {
        options.explicit_module_name_mapper = true;
        options.module_name_mapper = candidate.module_name_mapper;
    }
    if candidate.deadlines.case.is_some() {
        options.deadlines.case = candidate.deadlines.case;
    }
    if candidate.projects.is_some() {
        options.projects = candidate.projects;
    }
    options.unread.extend(candidate.unread);
    options.roots_unread |= candidate.roots_unread;
    options.partly_read |= candidate.partly_read;
}
