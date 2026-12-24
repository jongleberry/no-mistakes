use super::{calls, objects, possible, read, Ctx, Options, Scope, Unstable, Want};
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
        program: None,
        unstable: &Unstable::default(),
        lenient: true,
    };
    // The object reader takes the first argument of the call behind a name for the
    // whole project, so `mergeConfig(shared, { ... })` would become `shared`.
    let named = match unwrap_ts_wrappers(expression) {
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => {
            Some(read(expression, Want::ObjectOrCallback, scope, ctx)?)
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
        // That reader sees neither a later write to the object nor a base that a
        // function of the repository adds to it.
        let changed = named.is_some_and(|config| config.gap.is_some());
        options.incomplete_projects |= changed || calls::wraps_config(expression, ctx);
        return Ok(options);
    }
    let config = read(expression, Want::ObjectOrCallback, scope, ctx)?;
    Ok(if config.read {
        proven(config.options)
    } else {
        function_returns::unresolved_entry()
    })
}
