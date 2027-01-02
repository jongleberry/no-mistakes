use super::{
    line_of, push_unread, read_value, resolve_same_file_binding, AliasFind, AliasKind, Ctx,
    Expression, ListSource, ReadState,
};
use crate::integration_tests::test_config::vitest::options::AliasTarget;
use crate::integration_tests::test_config::vitest::project_arrays::objects::config_root::{
    config_root, cwd_path,
};
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;

pub(super) fn read_object(
    map: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    if !state.seen.insert(map.span.start) {
        push_unread(state.unread, ctx, map.span.start, state.field);
        return;
    }
    for property in &map.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let Some(key) = property.key.static_name() else {
                    push_unread(state.unread, ctx, property.span.start, state.field);
                    continue;
                };
                let Some(key) = key.as_str() else {
                    push_unread(state.unread, ctx, property.span.start, state.field);
                    continue;
                };
                let Some(target) = read_replacement(
                    &property.value,
                    property.span.start,
                    state.field,
                    ctx,
                    state.sources,
                ) else {
                    push_unread(state.unread, ctx, property.span.start, state.field);
                    continue;
                };
                // Object assignment replaces the value without moving the key past
                // overlapping prefixes. Separate alias maps still use runner precedence.
                if let Some((_, previous)) = state
                    .readable
                    .iter_mut()
                    .find(|(name, _)| matches!(name, AliasFind::Prefix(value) if value == key))
                {
                    *previous = target;
                } else {
                    state
                        .readable
                        .push((AliasFind::Prefix(key.to_owned()), target));
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                read_value(&spread.argument, AliasKind::Object, ctx, state);
            }
            ObjectPropertyKind::MethodProperty(method) => {
                push_unread(state.unread, ctx, method.span.start, state.field);
            }
        }
    }
    state.seen.remove(&map.span.start);
}

pub(super) fn read_array(
    list: &ArrayExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    if !state.seen.insert(list.span.start) {
        push_unread(state.unread, ctx, list.span.start, state.field);
        return;
    }
    for element in &list.elements {
        match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                read_value(&spread.argument, AliasKind::Array, ctx, state);
            }
            ArrayExpressionElement::Elision(elision) => {
                push_unread(state.unread, ctx, elision.span.start, state.field);
            }
            other => {
                let Some(expr) = other.as_expression() else {
                    push_unread(state.unread, ctx, other.span().start, state.field);
                    continue;
                };
                match read_array_entry(expr, state.field, ctx, state.sources) {
                    Some(pair) => state.readable.push(pair),
                    None => push_unread(state.unread, ctx, expr.span().start, state.field),
                }
            }
        }
    }
    state.seen.remove(&list.span.start);
}

fn read_array_entry(
    expr: &Expression<'_>,
    field: &'static str,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Option<(AliasFind, AliasTarget)> {
    let entry_offset = expr.span().start;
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
                find = Some(
                    crate::integration_tests::test_config::vitest::mappings::parse_find_literal(
                        resolved,
                    )?,
                );
            }
            "replacement" => {
                replacement = Some(read_replacement(
                    &property.value,
                    entry_offset,
                    field,
                    ctx,
                    sources,
                )?);
            }
            _ => return None,
        }
    }
    Some((find?, replacement?))
}

fn read_replacement(
    value: &Expression<'_>,
    entry_offset: u32,
    field: &'static str,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> Option<AliasTarget> {
    let resolved = resolve_same_file_binding(value, ctx, sources)?;
    if let Some(target) = config_root(resolved, ctx).ok().flatten() {
        return Some(AliasTarget::Resolved(
            no_mistakes_invocation::RepoPath::slash_os_display(&target),
            crate::integration_tests::test_config::vitest::mappings::module_url_site(value, ctx),
        ));
    }
    let rel = cwd_path(resolved, ctx)?;
    Some(AliasTarget::Cwd {
        rel,
        site: UnreadVitestAlias {
            path: ctx.path.to_path_buf(),
            line: line_of(ctx, entry_offset),
            offset: entry_offset,
            field,
        },
    })
}
