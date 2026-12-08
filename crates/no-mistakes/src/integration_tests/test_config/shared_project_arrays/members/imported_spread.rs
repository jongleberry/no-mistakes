use super::{imported_member_options_from, Context, ImportBinding, MemberOps};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn imported_spread_member_options<T>(
    object: &ObjectExpression<'_>,
    member: &str,
    invalidated_at: Option<usize>,
    ctx: &mut Context<'_, '_>,
    ops: &MemberOps<T>,
) -> Result<Vec<T>> {
    let mut found = Vec::new();
    for (index, property) in object.properties.iter().enumerate() {
        if invalidated_at.is_some_and(|invalidated| index <= invalidated) {
            continue;
        }
        let ObjectPropertyKind::SpreadProperty(spread) = property else {
            continue;
        };
        let Expression::Identifier(identifier) = unwrap_ts_wrappers(&spread.argument) else {
            continue;
        };
        let Some(import) = ctx.imports.get(identifier.name.as_str()).cloned() else {
            continue;
        };
        let options = if import.imported == "*" {
            (ops.imported_options)(
                &ImportBinding {
                    source: import.source,
                    imported: member.to_string(),
                },
                ctx,
            )?
        } else {
            imported_member_options_from(&import, member, ctx.path, ctx, ops)?
        };
        if !options.is_empty() {
            found = options;
        }
    }
    Ok(found)
}
