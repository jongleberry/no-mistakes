mod aliases;
mod conditions;
use super::{
    deadlines::declaration, pattern_arrays::resolve_pattern_array, setup_dependencies, shared, Ctx,
    Extends, Options, VitestSetupField,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::TestScope;
use anyhow::Result;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_span::GetSpan;
pub(super) fn merge_property(
    options: &mut Options,
    name: Option<String>,
    value: &Expression<'_>,
    nested_test: bool,
    ctx: &mut Ctx<'_, '_>,
) -> Result<()> {
    conditions::read(options, name.as_deref(), value, ctx);
    if !nested_test {
        merge_test_property(options, name.as_deref(), value, ctx);
    }
    let resolved = shared::expression_value(value, &ctx.bindings);
    match name.as_deref() {
        Some("plugins") if !ctx.test_scope.is_nested() => {
            options.plugins_declared = true;
            options.storybook = super::plugin::read(resolved, ctx);
            options.unread_storybook = (options.storybook.is_none()
                && super::plugin::references_addon(resolved, ctx))
            .then(|| ctx.path.to_owned());
            options.workers_plugin_inputs = Some(super::workers_inputs::from_plugins(value, ctx));
        }
        Some("alias") if ctx.test_scope.is_nested() => {
            options.test_alias_sources.clear();
            options.test_aliases = aliases::read_map(value, ctx, &mut options.test_alias_sources)
                .map_or(RuntimeAliases::Unknown, RuntimeAliases::Vite);
        }
        Some("resolve") if !ctx.test_scope.is_nested() => {
            options.alias_sources.clear();
            options.aliases = aliases::read(value, ctx, &mut options.alias_sources)
                .map_or(RuntimeAliases::Unknown, RuntimeAliases::Vite);
        }
        Some("name") => options.name = static_project_name(resolved, ctx.source),
        Some("dir") if ctx.test_scope == TestScope::Test => {
            options.discovery_dir = Some(super::config_root::config_root(value, ctx));
        }
        Some("root") => {
            let root = super::config_root::config_root(value, ctx);
            let unread = root.is_err();
            let nested = ctx.test_scope.is_nested();
            options.set_root(nested, (root.unwrap_or_default(), unread));
        }
        Some("extends") => {
            options.extends = match unwrap_ts_wrappers(resolved) {
                Expression::BooleanLiteral(boolean) => Some(if boolean.value {
                    Extends::True
                } else {
                    Extends::False
                }),
                _ => Some(
                    shared::optional_string(resolved, ctx.source)
                        .map(Extends::Config)
                        .unwrap_or(Extends::Unknown {
                            path: ctx.path.to_path_buf(),
                            span: Some((value.span().start, value.span().end)),
                        }),
                ),
            };
            if !ctx.test_scope.is_nested() {
                options.deadline_extends = options.extends.clone();
            }
        }
        Some("enabled") => {
            if let Expression::BooleanLiteral(flag) = unwrap_ts_wrappers(resolved) {
                options.enabled = Some(Ok(flag.value));
            } else if ctx.test_scope == TestScope::Suite {
                options.enabled = Some(Err(()));
            }
        }
        Some(key @ ("include" | "exclude")) => {
            if let Err(error) = read_patterns(options, key, value, ctx) {
                if ctx.test_scope != TestScope::Suite {
                    return Err(error);
                }
                // A dynamic suite include is explicit, so it cannot use the enabled default.
                options.incomplete_projects = true;
                if key == "include" {
                    options.include = Some(Vec::new());
                } else {
                    options.exclude = None;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
fn read_patterns(
    options: &mut Options,
    key: &str,
    value: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<()> {
    use super::pattern_arrays::{sources, Patterns};
    let list = match resolve_pattern_array(value, ctx, key) {
        Err(_) if sources::takes_changed_name(value, ctx) => Patterns {
            changed: true,
            ..Patterns::default()
        },
        result => result?,
    };
    if key == "include" {
        let unread = list.changed || list.unread_spread;
        if ctx.test_scope != TestScope::Suite && list.values.is_empty() && !unread {
            anyhow::bail!("expected string literal or string array for include");
        }
        options.include_gap =
            super::super::super::options::IncludeGap::from_list(unread, list.unread_spread);
        options.include_sources = vec![sources::of_include(value, ctx)];
        options.include = Some(list.values);
    } else {
        options.exclude_sources = sources::of_list(value, ctx)?;
        options.unread_exclude = list.changed;
        if list.unread_spread {
            crate::integration_tests::runner_config::record_vitest_pattern_gap(ctx.path, "exclude");
        }
        options.exclude = Some(list.values);
    }
    Ok(())
}

fn merge_test_property(
    options: &mut Options,
    name: Option<&str>,
    value: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) {
    if let Some(field) = super::modules::field(name) {
        let dependencies = setup_dependencies(value, field, ctx);
        options.modules.insert(field, dependencies);
        return;
    }
    match name {
        Some("includeSource") if ctx.test_scope.is_nested() => {
            let mut source = super::pattern_arrays::sources::of_include(value, ctx);
            let gap = resolve_pattern_array(value, ctx, "includeSource").map_or(true, |list| {
                source.patterns = list.values;
                list.unread_spread || list.changed
            });
            let line = super::super::line_for_offset(ctx.source, value.span().start);
            options.suites.set_source(source, line, gap);
        }
        Some("sequence") => options.concurrent = super::concurrent::sequence(value, ctx),
        Some("testTimeout") => options.deadlines.case = Some(declaration(value, ctx.path)),
        Some("hookTimeout") => options.deadlines.hook = Some(declaration(value, ctx.path)),
        Some("pool") => {
            options.workers_pool = super::workers_inputs::is_workers_pool_expr(value, ctx);
        }
        Some("poolOptions") => {
            options.workers_pool_inputs =
                Some(super::workers_inputs::from_pool_options(value, ctx));
        }
        Some("setupFiles") => {
            let setups = setup_dependencies(value, VitestSetupField::SetupFiles, ctx);
            options.setup_files_cleared = setups.is_empty();
            options.setup_files = Some(setups);
        }
        Some("globalSetup") => {
            let setups = setup_dependencies(value, VitestSetupField::GlobalSetup, ctx);
            options.global_setup_cleared = setups.is_empty();
            options.global_setup = Some(setups);
        }
        Some(key @ ("typecheck" | "benchmark")) => merge_suite(options, key, value, ctx),
        _ => {}
    }
}

fn merge_suite(options: &mut Options, key: &str, value: &Expression<'_>, ctx: &mut Ctx<'_, '_>) {
    // An explicit empty include disables this suite without invalidating its project.
    let previous = std::mem::replace(&mut ctx.test_scope, TestScope::Suite);
    let parsed = super::expression_object_options(value, ctx);
    ctx.test_scope = previous;
    let nested = parsed.ok().flatten().unwrap_or_else(|| Options {
        incomplete_projects: true,
        ..Options::default()
    });
    let suite = options.suites.get_mut(key);
    suite.unresolved = (nested.incomplete_projects
        || nested.hidden_fields
        || nested.unread_exclude
        || nested.include_gap.unread
        || nested.unresolved_entry)
        .then(|| ctx.path.to_owned());
    suite.enabled = nested
        .enabled
        .map(|flag| flag.map_err(|()| ctx.path.to_owned()));
    suite.include = nested.include;
    suite.exclude = nested.exclude;
}

include!("properties/name.rs");
