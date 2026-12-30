use super::super::{deadlines, shared};
use super::ast_extract::{
    extract_module_name_mapper, extract_setup_list, extract_single_setup, extract_string_array,
};
use super::{JestProjectEntry, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::types::VitestSetupField;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

mod assignments;
mod display;
mod setup;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
mod factory;
mod patterns;
pub(in super::super) mod root_dir;
mod spreads;
mod written;
use display::extract_display_name;
use spreads::Scope;

pub(super) fn parse_program_options(
    program: &Program<'_>,
    source: &str,
    path: &std::path::Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Result<JestRawOptions> {
    let scope = Scope::new(program, path, resolver, &BTreeSet::new());
    let bindings = shared::top_level_object_bindings(program);
    let found = shared::default_export_object(program, &bindings)
        .or_else(|| factory::returned_object(program, &bindings));
    let mut options = match found {
        Some(object) => parse_object_options(object, &bindings, source, &scope)?,
        None => {
            record_unresolved_jest_config(path, 1);
            JestRawOptions::default()
        }
    };
    let names = assignments::exported_names(program, &bindings);
    let changed = assignments::apply(program, &names, &bindings, source, &scope, &mut options)?;
    options.partly_read |= changed || found.is_none();
    if options.partly_read || written::merges_objects(program, &bindings) {
        let written = written::options(program, &names, &bindings, source, &scope, &options)?;
        options.written = Some(Box::new(written));
    }
    Ok(options)
}

fn parse_object_options(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<JestRawOptions> {
    let mut options = JestRawOptions::default();
    apply_object_properties(
        object,
        bindings,
        source,
        scope,
        &mut BTreeSet::new(),
        &mut options,
    )?;
    Ok(options)
}

fn apply_object_properties(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    seen_spreads: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<()> {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(target) =
                    shared::expression_config_object(&spread.argument, bindings, seen_spreads)
                {
                    apply_object_properties(
                        target,
                        bindings,
                        source,
                        scope,
                        seen_spreads,
                        options,
                    )?;
                } else if !scope.apply_import(&spread.argument, options)? {
                    let line = line_number(source, spread.span().start) as u32;
                    record_unresolved_jest_config(scope.path, line);
                    options.test_match_has_dynamic = true;
                    options.partly_read = true;
                    let unread = setup::unread(None, source, &spread.argument, scope.path, line);
                    setup::add(options, unread);
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = shared::property_key_name(&prop.key) else {
                    continue;
                };
                let value = shared::expression_value(&prop.value, bindings);
                apply_property(&key, value, bindings, source, scope, options)?;
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    Ok(())
}

fn apply_property(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<()> {
    let path = scope.path;
    let value = unwrap_ts_wrappers(value);
    let unresolved = |_: &anyhow::Error| {
        record_unresolved_jest_config(path, line_number(source, value.span().start) as u32);
    };
    match key {
        "displayName" => options.display_name = extract_display_name(value, bindings, source),
        "rootDir" => {
            options.root_dir = root_dir::evaluate(value, bindings, source, path);
            let line = line_number(source, value.span().start) as u32;
            let unread = options.root_dir.is_none().then_some((path, line));
            options.set_unread("rootDir", unread);
            if unread.is_some() {
                record_unresolved_jest_config(path, line);
            }
        }
        "roots" => {
            options.roots = extract_string_array(value, bindings, source, "roots")
                .inspect_err(unresolved)
                .ok();
            options.roots_unread = options.roots.is_none();
        }
        "testMatch" | "testRegex" | "testPathIgnorePatterns" => {
            patterns::apply(key, value, bindings, source, path, options);
        }
        "setupFiles" | "setupFilesAfterEnv" | "globalSetup" | "globalTeardown" => {
            setup::replace(key, value, bindings, source, path, options);
        }
        "moduleNameMapper" => {
            let mapper =
                extract_module_name_mapper(value, bindings, source).inspect_err(unresolved);
            options.mapper_unread = mapper.is_err();
            options.module_name_mapper = mapper.unwrap_or_default();
        }
        "testTimeout" => {
            options.deadlines.case = Some(deadlines::declaration(value, path));
        }
        "projects" => {
            let projects = extract_projects(value, bindings, source, scope)?;
            options.partly_read |= projects.iter().any(JestProjectEntry::is_partly_read);
            options.projects = Some(projects);
        }
        _ => {}
    }
    Ok(())
}

fn extract_projects(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Vec<JestProjectEntry>> {
    let line = line_number(source, value.span().start) as u32;
    let Expression::ArrayExpression(array) = value else {
        return Ok(vec![JestProjectEntry::Dynamic { line }]);
    };
    let mut entries = Vec::new();
    for element in &array.elements {
        let Some(expr) = element.as_expression() else {
            entries.push(JestProjectEntry::Dynamic { line });
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        if let Some(path_str) = shared::optional_string(resolved, source) {
            entries.push(JestProjectEntry::Path(path_str));
            continue;
        }
        let mut seen = BTreeSet::new();
        if let Some(object) = shared::expression_config_object(resolved, bindings, &mut seen) {
            let child = parse_object_options(object, bindings, source, scope)?;
            entries.push(JestProjectEntry::Inline(Box::new(child)));
        } else {
            let item_line = line_number(source, expr.span().start) as u32;
            entries.push(JestProjectEntry::Dynamic { line: item_line });
        }
    }
    Ok(entries)
}
