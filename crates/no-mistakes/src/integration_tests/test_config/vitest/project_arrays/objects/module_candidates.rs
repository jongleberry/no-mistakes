use super::{shared, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectPropertyKind};
use std::collections::BTreeSet;

/// Keep possible module names alongside the dynamic warning. Only values of
/// the requested property can name a module, never the condition or sibling keys.
pub(super) fn literals(value: &Expression<'_>, key: &str, ctx: &Ctx<'_, '_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut pending = vec![value];
    // A cyclic local binding or a shared subtree must not expand indefinitely.
    let mut seen = BTreeSet::new();
    while let Some(value) = pending.pop() {
        let value = unwrap_ts_wrappers(shared::expression_value(value, &ctx.bindings));
        let span = oxc_span::GetSpan::span(value);
        if !seen.insert((span.start, span.end)) {
            continue;
        }
        match value {
            Expression::ConditionalExpression(branch) => {
                pending.extend([&branch.consequent, &branch.alternate]);
            }
            Expression::LogicalExpression(logical) => {
                pending.push(&logical.right);
                if logical.operator != LogicalOperator::And {
                    pending.push(&logical.left);
                }
            }
            Expression::ObjectExpression(object) => {
                for property in object.properties.iter().rev() {
                    match property {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push(&spread.argument);
                        }
                        ObjectPropertyKind::ObjectProperty(prop)
                            if shared::property_key_name(&prop.key).as_deref() == Some(key) =>
                        {
                            let value = shared::expression_value(&prop.value, &ctx.bindings);
                            if let Some(name) =
                                shared::optional_string(unwrap_ts_wrappers(value), ctx.source)
                            {
                                names.insert(name);
                            }
                            break;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    names
}
