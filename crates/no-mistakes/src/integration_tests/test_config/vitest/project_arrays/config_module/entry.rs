use super::{objects, possible, read, Ctx, Options, Scope, Unstable, Want};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::project_arrays::function_returns;
use anyhow::Result;
use oxc_ast::ast::Expression;

/// An entry of `test.projects`: an object, `defineProject({ ... })`, a callback, or
/// the name of one of these.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn project_entry(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Options> {
    let scope = Scope {
        projects: super::parts::Expansion::Local,
        program: None,
        argument: None,
        unstable: &Unstable::default(),
        lenient: true,
    };
    // The object reader takes the first argument of the call behind a name for the
    // whole project, so `mergeConfig(shared, { ... })` would become `shared`. A helper
    // without arguments can return such a name.
    let named = match unwrap_ts_wrappers(expression) {
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            Some(read(expression, Want::ObjectOrCallback, scope, ctx)?)
        }
        Expression::CallExpression(call) if call.arguments.is_empty() => {
            Some(read(expression, Want::ObjectOrCallback, scope, ctx)?).filter(|config| config.read)
        }
        _ => None,
    };
    let proven = |options| Options {
        proven_only: true,
        ..options
    };
    if let Some(config) = named.as_ref().filter(|config| config.called) {
        // Dropping the entry would lose the tests that only this project runs.
        return Ok(if config.read {
            proven(config.options.clone())
        } else {
            possible::unread_config()
        });
    }
    if let Some(mut options) = objects::expression_object_options(expression, ctx)? {
        // That reader does not see a later write to the object, or a wrapper around it.
        if let Some(config) = named {
            options.incomplete_projects |= config.gap.is_some();
            options.unread_include |= config.options.unread_include;
            options.unread_root |= config.options.unread_root;
            options.proven_only |= config.partial;
        }
        return Ok(options);
    }
    let config = read(expression, Want::ObjectOrCallback, scope, ctx)?;
    Ok(if config.read {
        proven(config.options)
    } else {
        function_returns::unresolved_entry()
    })
}
