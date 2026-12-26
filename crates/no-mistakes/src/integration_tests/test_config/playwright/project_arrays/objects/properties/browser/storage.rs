use super::{shared, Ctx, ExprMap, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// An opaque spread may leave the last written storageState intact.
/// Only visit the named setting and objects spread into the same use.
pub(super) fn retain_written<'a>(
    options: &mut Options,
    object: &'a ObjectExpression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
) {
    let mut pending = vec![object];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(object) = pending.pop() {
        if !seen.insert(object.span.start) {
            continue;
        }
        for property in object.properties.iter().rev() {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let argument = shared::expression_value(&spread.argument, bindings);
                    if let Expression::ObjectExpression(inner) = unwrap_ts_wrappers(argument) {
                        pending.push(inner);
                    }
                }
                ObjectPropertyKind::ObjectProperty(p)
                    if crate::ast::property_key_name(&p.key).as_deref() == Some("storageState") =>
                {
                    let value = shared::expression_value(&p.value, bindings);
                    if let Some(path) =
                        shared::optional_string(unwrap_ts_wrappers(value), ctx.source)
                    {
                        options.storage_state.paths.insert(path);
                    }
                    break;
                }
                ObjectPropertyKind::MethodProperty(p)
                    if crate::ast::property_key_name(&p.key).as_deref() == Some("storageState") =>
                {
                    break
                }
                _ => {}
            }
        }
    }
}
