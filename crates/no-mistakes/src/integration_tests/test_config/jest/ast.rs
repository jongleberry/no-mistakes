use super::super::{deadlines, shared};
use super::ast_extract::{extract_setup_list, extract_single_setup, extract_string_array};
use super::{JestProjectEntry, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::types::VitestSetupField;
use anyhow::Result;
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

mod assign;
mod assignments;
mod display;
mod environment;
mod factory_call;
mod json_merge;
mod setup;
mod transform;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
mod factory;
pub(super) use factory::exported_expression;
mod mapper;
mod patterns;
mod projects;
pub(in super::super) mod root_dir;
mod spreads;
mod written;
use display::extract_display_name;
use projects::extract_projects;
pub(super) use spreads::Scope;

mod program;
pub(super) use program::parse_program_options;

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
                let spread_val =
                    unwrap_ts_wrappers(shared::expression_value(&spread.argument, bindings));
                if let Some(call) = assign::as_object_assign(spread_val) {
                    assign::apply_object_assign(
                        call,
                        bindings,
                        source,
                        scope,
                        seen_spreads,
                        options,
                    )?;
                } else if factory_call::try_apply_factory_call(
                    spread_val, bindings, source, scope, options,
                )? {
                    continue;
                } else if let Some(target) =
                    shared::plain_config_object(&spread.argument, bindings, seen_spreads)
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
                    environment::opaque_may_override(
                        source,
                        spread.span().start,
                        scope.path,
                        options,
                    );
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
        "transform" => transform::read(value, bindings, source, scope, options),
        "preset" | "transformIgnorePatterns" => {
            options.transforms.read(key, value, bindings, source, path);
        }
        "displayName" => options.display_name = extract_display_name(value, bindings, source),
        "testEnvironment" => environment::apply_test_environment(value, source, path, options),
        "testEnvironmentOptions" => {
            environment::apply_test_environment_options(value, bindings, source, scope, options);
        }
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
            options.module_extensions = extract_string_array(value, bindings, source, key)
                .map_or(ModuleExtensions::Unknown, ModuleExtensions::Known);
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
            mapper::extract(value, bindings, source, scope, options);
            options.explicit_module_name_mapper = true;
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

/// The supplying module contributes the options, but Babel still resolves
/// plugin and preset names from the config it loaded.
pub(super) fn exported_module(
    program: &Program<'_>,
    path: &std::path::Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Option<std::path::PathBuf> {
    let scope = Scope::new(program, path, resolver, &BTreeSet::new());
    if let Some(expr) = factory::exported_expression(program) {
        return scope
            .resolve_local_import(expr)
            .filter(|(_, name)| name == "default")
            .map(|(path, _)| path);
    }
    let import = super::super::shared_project_arrays::sourced_reexport(program, "default")?;
    resolver.resolve(&import.source, path)
}
