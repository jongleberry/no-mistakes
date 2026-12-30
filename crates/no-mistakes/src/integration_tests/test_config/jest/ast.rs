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
mod mapper;
mod patterns;
mod projects;
pub(in super::super) mod root_dir;
mod spreads;
mod written;
use display::extract_display_name;
use projects::extract_projects;
use spreads::Scope;

pub(super) fn parse_program_options(
    program: &Program<'_>,
    source: &str,
    path: &std::path::Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Result<JestRawOptions> {
    let mut scope = Scope::new(program, path, resolver, &BTreeSet::new());
    let mut bindings = shared::top_level_object_bindings(program);
    let (found, body) = factory::config(program, &mut bindings, &mut scope.callback);
    let mut options = match found {
        Some(object) => parse_object_options(object, &bindings, source, &scope)?,
        None => {
            record_unresolved_jest_config(path, 1);
            let mut options = JestRawOptions::default();
            if let Some(value) = body.and_then(factory::last_return) {
                setup::factory_input(value, &bindings, source, path, &mut options);
            }
            options
        }
    };
    if let Some(object) = found.filter(|_| options.mapper_unread && body.is_none()) {
        mapper::recover(program, object, &bindings, source, &mut options);
    }
    let names = assignments::exported_names(program, &bindings);
    let changed = assignments::apply(program, &names, &bindings, source, &scope, &mut options)?;
    if let (Some(body), Some(object)) = (body, found) {
        let changed = factory::changed(program, body, &bindings);
        factory::lists::apply(body, object, &bindings, source, path, &mut options, changed);
    }
    if let Some(object) = found {
        setup::module_writes(program, object, &bindings, source, path, &mut options);
    }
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
                    // The first object argument supplies candidates, but a factory
                    // can also add setup modules of its own.
                    if scope.callback
                        && matches!(
                            unwrap_ts_wrappers(shared::expression_value(
                                &spread.argument,
                                bindings
                            )),
                            Expression::CallExpression(_)
                        )
                    {
                        setup::unread_spread(spread, source, scope.path, options);
                    }
                } else if !scope.apply_import(&spread.argument, options)? {
                    let line = line_number(source, spread.span().start) as u32;
                    record_unresolved_jest_config(scope.path, line);
                    options.test_match_has_dynamic = true;
                    options.partly_read = true;
                    setup::spread(spread, bindings, source, scope, options);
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
        "moduleFileExtensions" => {
            options.module_extensions =
                extract_string_array(value, bindings, source, key).unwrap_or_default();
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
            extract_module_name_mapper(value, bindings, source, path, options);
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
