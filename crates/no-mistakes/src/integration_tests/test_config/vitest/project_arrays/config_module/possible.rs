//! Configs that were not read, but that tests can still belong to. They keep the
//! runner's default patterns, and none of these tests is proven to be theirs.
use super::parts::{obscure_deadlines, read_object};
use super::{Config, Ctx, Options, Scope};
use anyhow::Result;
use oxc_ast::ast::ObjectExpression;

/// A preset such as `createConfig({ environment: 'jsdom' })` can return any config.
pub(super) fn from_preset(
    unread: Config,
    input: &ObjectExpression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let lenient = Scope {
        lenient: true,
        ..scope
    };
    let mut config = read_object(input, lenient, ctx)?;
    config.read = true;
    config.partial = true;
    config.gap = unread.gap;
    mark(&mut config.options);
    obscure_deadlines(&mut config.options, input.span, ctx);
    Ok(config)
}

/// A config that was not read. Its `root` is unknown, so tests in any folder that no
/// project matches can be its own.
pub(in crate::integration_tests::test_config::vitest) fn unread_config() -> Options {
    let mut options = Options::default();
    mark(&mut options);
    options.proven_only = true;
    options
}

/// Next to an entry that was read, an unread entry of `projects` would lose its tests:
/// only without any read entry do the default patterns of the root find them. The entry
/// can set a `root`, so tests in any folder that no project matches can be its own.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn keep_unread_entries(
    entries: &mut Vec<Options>,
) {
    if entries.iter().all(|entry| entry.unresolved_entry) {
        return;
    }
    let mut without_file = false;
    for entry in entries.iter_mut().filter(|entry| entry.unresolved_entry) {
        if entry.standalone_config_path.is_some() {
            entry.unresolved_entry = false;
            entry.proven_only = true;
            mark(entry);
        } else {
            without_file = true;
        }
    }
    if without_file {
        entries.push(unread_config());
    }
}

fn mark(options: &mut Options) {
    options.incomplete_projects = true;
    options.include_gap.unread = true;
    options.unread_root = true;
}
