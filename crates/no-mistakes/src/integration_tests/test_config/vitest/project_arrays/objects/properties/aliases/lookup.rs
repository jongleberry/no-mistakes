use super::super::super::pattern_arrays::static_local_member;
use super::super::super::static_members::member_chain;
use super::{imports, push_unread, read_value, AliasKind, Ctx, Expression, ReadState};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::project_arrays::imports::{
    literal_require_binding, ImportBinding,
};
use oxc_ast::ast::StaticMemberExpression;
use oxc_span::GetSpan;

pub(super) fn read_ident(
    name: &str,
    offset: u32,
    kind: AliasKind,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    if ctx.reassigned.contains(name) {
        push_unread(state.unread, ctx, offset, state.field);
    } else if let Some(bound) = ctx.bindings.get(name).copied() {
        if let Some(import) = literal_require_binding(bound) {
            imports::read_imported(&import, None, kind, ctx, offset, state);
        } else {
            read_local_binding(bound, offset, kind, ctx, state);
        }
    } else if let Some(import) = ctx.imports.get(name).cloned() {
        imports::read_imported(&import, None, kind, ctx, offset, state);
    } else {
        push_unread(state.unread, ctx, offset, state.field);
    }
}

pub(super) fn read_member(
    member: &StaticMemberExpression<'_>,
    offset: u32,
    kind: AliasKind,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    let Some((root, chain)) = member_chain(member) else {
        return push_unread(state.unread, ctx, offset, state.field);
    };
    if ctx.reassigned.contains(&root) {
        return push_unread(state.unread, ctx, offset, state.field);
    }
    if let Some(bound) = ctx.bindings.get(&root).copied() {
        if chain.len() == 1 {
            if let Some(import) = literal_require_binding(bound) {
                return imports::read_imported(&import, Some(&chain[0]), kind, ctx, offset, state);
            }
        }
        match static_local_member(&root, &chain, &ctx.bindings, &ctx.reassigned) {
            Some(target) => read_local_binding(target, offset, kind, ctx, state),
            None => push_unread(state.unread, ctx, offset, state.field),
        }
        return;
    }
    if let (Some(prop), Some(import)) = (
        chain.first().filter(|_| chain.len() == 1),
        ctx.imports.get(&root).cloned(),
    ) {
        if import.imported == "*" {
            let reexport = ImportBinding {
                source: import.source,
                imported: prop.clone(),
            };
            return imports::read_imported(&reexport, None, kind, ctx, offset, state);
        }
        return imports::read_imported(&import, Some(prop), kind, ctx, offset, state);
    }
    push_unread(state.unread, ctx, offset, state.field);
}

fn read_local_binding(
    target: &Expression<'_>,
    offset: u32,
    kind: AliasKind,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    // Array and object readers track their own span starts; guarding them here
    // would collide with the inner literal when wrapped in `as const`.
    let track = !matches!(
        unwrap_ts_wrappers(target),
        Expression::ArrayExpression(_) | Expression::ObjectExpression(_)
    );
    if !track || state.seen.insert(target.span().start) {
        read_value(target, kind, ctx, state);
        if track {
            state.seen.remove(&target.span().start);
        }
    } else {
        push_unread(state.unread, ctx, offset, state.field);
    }
}
