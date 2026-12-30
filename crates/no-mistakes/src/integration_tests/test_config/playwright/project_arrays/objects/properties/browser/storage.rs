use super::{shared, Ctx, ExprMap, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectPropertyKind};
use oxc_span::GetSpan;

/// An opaque spread may leave the last written storageState intact.
/// Only visit the named setting and objects spread into the same use.
pub(super) fn retain_written<'a>(
    options: &mut Options,
    value: &'a Expression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
) {
    let mut pending = vec![value];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(value) = pending.pop() {
        let value = unwrap_ts_wrappers(shared::expression_value(value, bindings));
        if !seen.insert(value.span().start) {
            continue;
        }
        let object = match value {
            Expression::ObjectExpression(object) => object,
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
                continue;
            }
            Expression::LogicalExpression(logical) => {
                if logical.operator != LogicalOperator::And {
                    pending.push(&logical.left);
                }
                pending.push(&logical.right);
                continue;
            }
            _ => continue,
        };
        for property in object.properties.iter().rev() {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    pending.push(&spread.argument);
                }
                ObjectPropertyKind::ObjectProperty(p)
                    if crate::ast::property_key_name(&p.key).as_deref() == Some("storageState") =>
                {
                    let value = unwrap_ts_wrappers(shared::expression_value(&p.value, bindings));
                    if let Some(path) = shared::optional_string(value, ctx.source) {
                        options.storage_state.paths.insert(path);
                    } else if !matches!(value, Expression::ObjectExpression(_))
                        && !super::is_undefined(value, ctx)
                    {
                        options.storage_state.unread_line =
                            Some(no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                                ctx.source,
                                p.span.start as usize,
                            ));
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
