use super::{direct, references_addon, shared, unwrap_ts_wrappers, Ctx};
use crate::integration_tests::test_config::vitest::storybook::Plugins;
use oxc_ast::ast::{ArrayExpressionElement, Expression, LogicalOperator};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Presence {
    Always,
    Optional,
    Unknown,
}

impl Presence {
    // Array entries coexist. One guaranteed call is sufficient.
    fn alongside(self, other: Self) -> Self {
        match (self, other) {
            (Self::Always, _) | (_, Self::Always) => Self::Always,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::Optional,
        }
    }

    // Alternatives are exclusive. Both must supply the addon.
    fn either(self, other: Self) -> Self {
        match (self, other) {
            (Self::Always, Self::Always) => Self::Always,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::Optional,
        }
    }
}

fn entries<'a>(
    list: &'a oxc_ast::ast::ArrayExpression<'a>,
) -> impl DoubleEndedIterator<Item = &'a Expression<'a>> {
    list.elements.iter().filter_map(|element| match element {
        ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        _ => element.as_expression(),
    })
}

pub(in super::super) fn read(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> (Option<Plugins>, bool) {
    let mut plugins = Vec::new();
    let mut unread = false;
    let resolve = |item| unwrap_ts_wrappers(shared::expression_value(item, &ctx.bindings));
    let mut pending = vec![(resolve(value), false)];
    let mut states = BTreeMap::new();
    // Evaluate children first. A back edge sees Unknown until its binding is complete.
    while let Some((item, finish)) = pending.pop() {
        let key = (item.span().start, item.span().end);
        if !finish {
            if states.contains_key(&key) {
                continue;
            }
            states.insert(key, Presence::Unknown);
            pending.push((item, true));
            let child = |expr| (resolve(expr), false);
            match item {
                Expression::ArrayExpression(list) => pending.extend(entries(list).rev().map(child)),
                Expression::ConditionalExpression(choice) => {
                    pending.extend([child(&choice.alternate), child(&choice.consequent)])
                }
                Expression::LogicalExpression(logical) => {
                    pending.extend([child(&logical.right), child(&logical.left)])
                }
                _ => {}
            }
            continue;
        }
        let state = |expr| {
            let span = resolve(expr).span();
            states[&(span.start, span.end)]
        };
        let presence = match item {
            Expression::ArrayExpression(list) => entries(list)
                .map(state)
                .fold(Presence::Optional, Presence::alongside),
            Expression::ConditionalExpression(choice) => {
                state(&choice.consequent).either(state(&choice.alternate))
            }
            Expression::LogicalExpression(logical) => {
                // A short-circuited && returns a falsy value, never a plugin.
                let left = if logical.operator == LogicalOperator::And {
                    Presence::Optional
                } else {
                    state(&logical.left)
                };
                left.either(state(&logical.right))
            }
            _ => {
                if let Some(plugin) = direct(item, ctx) {
                    plugins.push(plugin);
                    Presence::Always
                } else {
                    unread = unread || references_addon(item, ctx);
                    match item {
                        Expression::BooleanLiteral(_)
                        | Expression::NullLiteral(_)
                        | Expression::ObjectExpression(_)
                        | Expression::BinaryExpression(_)
                        | Expression::UnaryExpression(_) => Presence::Optional,
                        _ => Presence::Unknown,
                    }
                }
            }
        };
        states.insert(key, presence);
    }
    let span = resolve(value).span();
    let presence = states[&(span.start, span.end)];
    unread |= !plugins.is_empty() && presence == Presence::Unknown;
    let result = (!plugins.is_empty()).then_some(Plugins {
        calls: plugins,
        optional: presence != Presence::Always,
    });
    (result, unread)
}
