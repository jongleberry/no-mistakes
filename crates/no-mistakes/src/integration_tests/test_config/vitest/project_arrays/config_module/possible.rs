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

/// A config that was not read, with the default patterns below its own folder.
pub(in crate::integration_tests::test_config::vitest) fn unread_config() -> Options {
    let mut options = Options::default();
    mark(&mut options);
    options.proven_only = true;
    options
}

/// Without any entry that was read, the default patterns of the root find the tests.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn keep_unread_files(
    entries: &mut [Options],
) {
    if entries.iter().all(|entry| entry.unresolved_entry) {
        return;
    }
    for entry in entries {
        if entry.unresolved_entry && entry.standalone_config_path.is_some() {
            entry.unresolved_entry = false;
            entry.proven_only = true;
            mark(entry);
        }
    }
}

/// A config whose object is behind a merge, an import or a callback. Next to entries
/// that were read, an unread entry of `projects` would lose its tests.
pub(super) fn without_object(mut config: Config) -> Config {
    config.options.proven_only = !config.plain_callback;
    let entries = &mut config.projects.options;
    let read = entries.iter().any(|entry| !entry.unresolved_entry);
    // An unread config file keeps the tests below its own folder.
    let unread = |entry: &Options| entry.unresolved_entry && entry.standalone_config_path.is_none();
    if read && entries.iter().any(unread) {
        entries.push(unread_config());
    }
    config
}

fn mark(options: &mut Options) {
    options.incomplete_projects = true;
    options.unread_include = true;
    options.unread_root = true;
}
