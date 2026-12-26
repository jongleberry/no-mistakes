use super::{shared, Ctx, Expression, ObjectPropertyKind};
use crate::codebase::ts_source::unwrap_ts_wrappers;

/// A spread or computed key can replace an earlier mapping.
pub(super) fn read(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Result<Vec<(String, String)>, ()> {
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
        let value = shared::expression_value(&field.value, &ctx.bindings);
        aliases = read_map(value, ctx)?;
    }
    Ok(aliases)
}

pub(super) fn read_map(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Result<Vec<(String, String)>, ()> {
    let mut aliases = Vec::new();
    let Expression::ObjectExpression(map) = unwrap_ts_wrappers(value) else {
        return Err(());
    };

    for property in &map.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Err(());
        };
        let key = property.key.static_name().ok_or(())?;
        let value = shared::expression_value(&property.value, &ctx.bindings);
        aliases.push((
            key.as_str().ok_or(())?.to_owned(),
            no_mistakes_invocation::RepoPath::slash_os_display(
                &super::super::config_root::config_root(value, ctx)?.ok_or(())?,
            ),
        ));
    }
    Ok(aliases)
}
