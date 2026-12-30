mod aliases;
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
    if !nested_test {
        merge_test_property(options, name.as_deref(), value, ctx);
    }
    let resolved = shared::expression_value(value, &ctx.bindings);
    match name.as_deref() {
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
                // Keep the other patterns and mark this suite incomplete. A dynamic
                // include is still explicit, so it cannot use the enabled default.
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
    if key == "include" {
        let include = resolve_pattern_array(value, ctx, "include")?;
        if ctx.test_scope != TestScope::Suite && include.values.is_empty() && !include.unread_spread
        {
            anyhow::bail!("expected string literal or string array for include");
        }
        options.unread_include = include.unread_spread || include.changed;
        options.include_sources = vec![sources::of_include(value, ctx)];
        options.include = Some(include.values);
    } else {
        let exclude = match resolve_pattern_array(value, ctx, "exclude") {
            // The other fields still apply, as for a spread of the same list.
            Err(_) if sources::takes_changed_name(value, ctx) => Patterns {
                changed: true,
                ..Patterns::default()
            },
            exclude => exclude?,
        };
        options.exclude_sources = sources::of_list(value, ctx)?;
        options.unread_exclude = exclude.changed;
        options.exclude = Some(exclude.values);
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
        || nested.unread_include
        || nested.unresolved_entry)
        .then(|| ctx.path.to_owned());
    suite.enabled = nested
        .enabled
        .map(|flag| flag.map_err(|()| ctx.path.to_owned()));
    suite.include = nested.include;
    suite.exclude = nested.exclude;
}

fn static_project_name(value: &Expression<'_>, source: &str) -> Option<String> {
    shared::optional_string(value, source).or_else(|| {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return None;
        };
        object
            .properties
            .iter()
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property)
                    if !property.key.is_computed()
                        && shared::property_key_name(&property.key).as_deref() == Some("label") =>
                {
                    shared::optional_string(&property.value, source)
                }
                _ => None,
            })
    })
}
