use super::{direct, references_addon, shared, unwrap_ts_wrappers, Ctx};
use crate::integration_tests::test_config::vitest::storybook::Plugins;
use oxc_ast::ast::{ArrayExpressionElement, Expression, LogicalOperator};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

fn entries<'a>(
    list: &'a oxc_ast::ast::ArrayExpression<'a>,
) -> impl DoubleEndedIterator<Item = (&'a Expression<'a>, bool)> {
    list.elements.iter().filter_map(|element| match element {
        ArrayExpressionElement::SpreadElement(spread) => Some((&spread.argument, true)),
        _ => element.as_expression().map(|expr| (expr, false)),
    })
}

pub(in super::super) fn read(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> (Option<Plugins>, bool) {
    let mut plugins = Vec::new();
    let mut unread = false;
    let resolve = |item| unwrap_ts_wrappers(shared::expression_value(item, &ctx.bindings));
    let mut imported_list = false;
    let mut pending = vec![(resolve(value), false)];
    let mut states = BTreeMap::new();
    // Evaluate children first. A cycle cannot prove that the addon is present.
    while let Some((item, finish)) = pending.pop() {
        let key = (item.span().start, item.span().end);
        if !finish {
            if states.contains_key(&key) {
                continue;
            }
            states.insert(key, false);
            pending.push((item, true));
            // Only a branch or spread can supply an opaque list here. An ordinary
            // plugin call is handled by references_addon like any other entry.
            let mut child = |(expr, list_position)| {
                let resolved = resolve(expr);
                imported_list |= list_position
                    && matches!(resolved, Expression::Identifier(id) if ctx.imports.contains_key(id.name.as_str()));
                (resolved, false)
            };
            match item {
                Expression::ArrayExpression(list) => pending.extend(entries(list).rev().map(child)),
                Expression::ConditionalExpression(choice) => pending.extend([
                    child((&choice.alternate, true)),
                    child((&choice.consequent, true)),
                ]),
                Expression::LogicalExpression(logical) => pending.extend([
                    child((&logical.right, true)),
                    child((&logical.left, logical.operator != LogicalOperator::And)),
                ]),
                _ => {}
            }
            continue;
        }
        let state = |expr| {
            let span = resolve(expr).span();
            states[&(span.start, span.end)]
        };
        // Array entries coexist, but alternatives must each supply the addon.
        let guaranteed = match item {
            Expression::ArrayExpression(list) => entries(list).any(|(expr, _)| state(expr)),
            Expression::ConditionalExpression(choice) => {
                state(&choice.consequent) && state(&choice.alternate)
            }
            Expression::LogicalExpression(logical) => {
                logical.operator != LogicalOperator::And
                    && state(&logical.left)
                    && state(&logical.right)
            }
            _ => {
                if let Some(plugin) = direct(item, ctx) {
                    plugins.push(plugin);
                    true
                } else {
                    unread = unread || references_addon(item, ctx);
                    false
                }
            }
        };
        states.insert(key, guaranteed);
    }
    let span = resolve(value).span();
    let guaranteed = states[&(span.start, span.end)];
    unread |= !plugins.is_empty() && imported_list;
    let result = (!plugins.is_empty()).then_some(Plugins {
        calls: plugins,
        optional: !guaranteed,
    });
    (result, unread)
}
