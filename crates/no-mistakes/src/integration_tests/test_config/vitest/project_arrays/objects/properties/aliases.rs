use super::super::pattern_arrays::sources::of_include;
use super::{shared, Ctx, Expression, ObjectPropertyKind};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::ListSource;

/// A spread or computed key can replace an earlier mapping.
pub(super) fn read(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Result<Vec<(String, String)>, ()> {
    let value = tracked(value, ctx, sources);
    let Expression::ObjectExpression(resolve) = unwrap_ts_wrappers(value) else {
        return Err(());
    };
    let mut aliases = Vec::new();
    for field in &resolve.properties {
        let ObjectPropertyKind::ObjectProperty(field) = field else {
            return Err(());
        };
        if field.key.static_name().ok_or(())? != "alias" {
            continue;
        }
        aliases = read_map(&field.value, ctx, sources)?;
    }
    Ok(aliases)
}

pub(super) fn read_map(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Result<Vec<(String, String)>, ()> {
    let mut aliases: Vec<(String, String)> = Vec::new();
    let value = tracked(value, ctx, sources);
    let Expression::ObjectExpression(map) = unwrap_ts_wrappers(value) else {
        return Err(());
    };

    for property in &map.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Err(());
        };
        let key = property.key.static_name().ok_or(())?;
        let value = tracked(&property.value, ctx, sources);
        let key = key.as_str().ok_or(())?;
        let target = no_mistakes_invocation::RepoPath::slash_os_display(
            &super::super::config_root::config_root(value, ctx)?.ok_or(())?,
        );
        // Object assignment replaces the value without moving the key past
        // overlapping prefixes. Separate alias maps still use runner precedence.
        if let Some((_, previous)) = aliases.iter_mut().find(|(name, _)| name == key) {
            *previous = target;
        } else {
            aliases.push((key.to_owned(), target));
        }
    }
    Ok(aliases)
}

fn tracked<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
    sources: &mut Vec<ListSource>,
) -> &'a Expression<'a> {
    let source = of_include(value, ctx);
    if !source.names.is_empty() {
        sources.push(source);
    }
    shared::expression_value(value, &ctx.bindings)
}
