use super::{imported_member_options, Context, ImportBinding, ObjectMemberOps};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// Reads `groups.unit` for `const groups = { ...imported }`. The last property that can
/// set the member wins, so the member is unknown when that property is not read.
pub(super) fn imported_spread_member_options<T>(
    object: &ObjectExpression<'_>,
    member: &str,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectMemberOps<T>,
) -> Result<Option<T>> {
    let mut found = None;
    for property in &object.properties {
        found = match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                spread_member_options(&spread.argument, member, ctx, ops)?
            }
            ObjectPropertyKind::ObjectProperty(property)
                if shared::property_key_name(&property.key).is_some_and(|key| key != member) =>
            {
                continue
            }
            _ => None,
        };
    }
    Ok(found)
}

fn spread_member_options<T>(
    spread: &Expression<'_>,
    member: &str,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectMemberOps<T>,
) -> Result<Option<T>> {
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(spread) else {
        return Ok(None);
    };
    let Some(import) = ctx.imports.get(identifier.name.as_str()).cloned() else {
        return Ok(None);
    };
    if import.imported != "*" {
        return imported_member_options(&import, member, ctx.path, ctx, ops);
    }
    let imported = member.to_string();
    let source = import.source;
    (ops.imported_options)(&ImportBinding { source, imported }, ctx)
}
