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

/// Next to entries that were read, an unread entry of `projects` would lose its tests.
pub(super) fn with_unread_entry(mut config: Config) -> Config {
    let entries = &mut config.projects.options;
    let unread = entries
        .iter()
        .filter(|entry| entry.unresolved_entry)
        .count();
    if (1..entries.len()).contains(&unread) {
        let mut entry = Options::default();
        mark(&mut entry);
        entries.push(entry);
    }
    config
}

fn mark(options: &mut Options) {
    options.incomplete_projects = true;
    options.unread_include = true;
    options.unread_root = true;
}
