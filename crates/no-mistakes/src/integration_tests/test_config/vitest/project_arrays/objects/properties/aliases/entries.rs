use super::{push_unread, resolve_same_file_binding, shared, Ctx, Expression, ListSource};
use crate::integration_tests::test_config::vitest::project_arrays::objects::config_root::config_root;
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

pub(super) fn read_object<'a>(
    map: &'a ObjectExpression<'a>,
    field: &'static str,
    ctx: &Ctx<'a, '_>,
    sources: &mut Vec<ListSource>,
    seen: &mut BTreeSet<u32>,
    readable: &mut Vec<(String, String)>,
    unread: &mut Vec<UnreadVitestAlias>,
) {
    if !seen.insert(map.span.start) {
        push_unread(unread, ctx, map.span.start, field);
        return;
    }
    for property in &map.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let Some(key) = property.key.static_name() else {
                    push_unread(unread, ctx, property.span.start, field);
                    continue;
                };
                let Some(key) = key.as_str() else {
                    push_unread(unread, ctx, property.span.start, field);
                    continue;
                };
                let Some(target) = read_replacement(&property.value, ctx, sources) else {
                    push_unread(unread, ctx, property.span.start, field);
                    continue;
                };
                // Object assignment replaces the value without moving the key past
                // overlapping prefixes. Separate alias maps still use runner precedence.
                if let Some((_, previous)) = readable.iter_mut().find(|(name, _)| name == key) {
                    *previous = target;
                } else {
                    readable.push((key.to_owned(), target));
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match resolve_same_file_binding(&spread.argument, ctx, sources) {
                    Some(Expression::ObjectExpression(nested)) => {
                        read_object(nested, field, ctx, sources, seen, readable, unread);
                    }
                    _ => push_unread(unread, ctx, spread.span.start, field),
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                push_unread(unread, ctx, method.span.start, field);
            }
        }
    }
    seen.remove(&map.span.start);
}

pub(super) fn read_array<'a>(
    list: &'a ArrayExpression<'a>,
    field: &'static str,
    ctx: &Ctx<'a, '_>,
    sources: &mut Vec<ListSource>,
    seen: &mut BTreeSet<u32>,
    readable: &mut Vec<(String, String)>,
    unread: &mut Vec<UnreadVitestAlias>,
) {
    if !seen.insert(list.span.start) {
        push_unread(unread, ctx, list.span.start, field);
        return;
    }
    for element in &list.elements {
        match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                match resolve_same_file_binding(&spread.argument, ctx, sources) {
                    Some(Expression::ArrayExpression(nested)) => {
                        read_array(nested, field, ctx, sources, seen, readable, unread);
                    }
                    _ => push_unread(unread, ctx, spread.span.start, field),
                }
            }
            ArrayExpressionElement::Elision(elision) => {
                push_unread(unread, ctx, elision.span.start, field);
            }
            other => {
                let Some(expr) = other.as_expression() else {
                    push_unread(unread, ctx, other.span().start, field);
                    continue;
                };
                match read_array_entry(expr, ctx, sources) {
                    Some(pair) => readable.push(pair),
                    None => push_unread(unread, ctx, expr.span().start, field),
                }
            }
        }
    }
    seen.remove(&list.span.start);
}

fn read_array_entry(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Option<(String, String)> {
    let Expression::ObjectExpression(entry) = resolve_same_file_binding(expr, ctx, sources)? else {
        return None;
    };
    let mut find = None;
    let mut replacement = None;
    for property in &entry.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        match property.key.static_name()?.as_str()? {
            "find" => {
                let resolved = resolve_same_file_binding(&property.value, ctx, sources)?;
                find = Some(shared::optional_string(resolved, ctx.source)?);
            }
            "replacement" => {
                replacement = Some(read_replacement(&property.value, ctx, sources)?);
            }
            _ => return None,
        }
    }
    Some((find?, replacement?))
}

fn read_replacement(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Option<String> {
    let resolved = resolve_same_file_binding(value, ctx, sources)?;
    let target = config_root(resolved, ctx).ok().flatten()?;
    Some(no_mistakes_invocation::RepoPath::slash_os_display(&target))
}
