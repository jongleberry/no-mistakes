use super::super::config_root::is_undefined;
use super::super::pattern_arrays::sources::of_include;
use super::{Ctx, Expression, ObjectPropertyKind};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::test_config::vitest::options::{
    AliasFind, AliasSite, AliasTarget, VitestAliases,
};
use crate::integration_tests::test_config::vitest::ListSource;
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;
use oxc_span::GetSpan;
use std::collections::BTreeSet;

mod entries;
mod entries_map;
mod imports;
mod lookup;
mod resolve;

pub(super) type AliasRead = (VitestAliases, Option<AliasSite>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum AliasKind {
    Any,
    Object,
    Array,
}

pub(super) struct ReadState<'a> {
    pub(super) field: &'static str,
    pub(super) sources: &'a mut Vec<ListSource>,
    pub(super) seen: &'a mut BTreeSet<u32>,
    pub(super) readable: &'a mut Vec<(AliasFind, AliasTarget)>,
    pub(super) unread: &'a mut Vec<UnreadVitestAlias>,
}

pub(super) fn read(
    value: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> AliasRead {
    let offset = value.span().start;
    let line = line_of(ctx, offset);
    let Some(resolved) = resolve_same_file_binding(value, ctx, sources) else {
        return (
            VitestAliases::unknown_at(ctx.path.to_path_buf(), line, offset, "resolve"),
            None,
        );
    };
    if is_undefined(resolved, ctx) {
        return (VitestAliases::empty_vite(), None);
    }
    let Expression::ObjectExpression(resolve) = resolved else {
        return (
            VitestAliases::unknown_at(ctx.path.to_path_buf(), line, offset, "resolve"),
            None,
        );
    };
    let mut out = resolve::ResolveOut::default();
    let mut seen = BTreeSet::new();
    resolve::read_resolve(resolve, ctx, sources, &mut seen, &mut out);
    let site = out.site.or(Some(AliasSite {
        path: ctx.path.to_path_buf(),
        line,
        offset,
    }));
    (VitestAliases::from_read(out.readable, out.unread), site)
}

pub(super) fn read_map(
    value: &Expression<'_>,
    field: &'static str,
    ctx: &mut Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> AliasRead {
    let offset = value.span().start;
    let site = Some(AliasSite {
        path: ctx.path.to_path_buf(),
        line: line_of(ctx, offset),
        offset,
    });
    let (mut readable, mut unread, mut seen) = (Vec::new(), Vec::new(), BTreeSet::new());
    let mut state = ReadState {
        field,
        sources,
        seen: &mut seen,
        readable: &mut readable,
        unread: &mut unread,
    };
    read_value(value, AliasKind::Any, ctx, &mut state);
    (VitestAliases::from_read(readable, unread), site)
}

pub(super) fn read_value(
    value: &Expression<'_>,
    kind: AliasKind,
    ctx: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) {
    let source = of_include(value, ctx);
    if !source.names.is_empty() {
        state.sources.push(source);
    }
    let expr = unwrap_ts_wrappers(value);
    if kind == AliasKind::Any && is_undefined(expr, ctx) {
        return;
    }
    let offset = value.span().start;
    match expr {
        Expression::ObjectExpression(map) if kind != AliasKind::Array => {
            entries::read_object(map, ctx, state);
        }
        Expression::ArrayExpression(list) if kind != AliasKind::Object => {
            entries::read_array(list, ctx, state);
        }
        Expression::CallExpression(_) if kind != AliasKind::Object => {
            let Some(map_expr) = entries_map::object_entries_map_arg(expr, ctx) else {
                push_unread(state.unread, ctx, offset, state.field);
                return;
            };
            let mut map_readable = Vec::new();
            let mut sub = ReadState {
                field: state.field,
                sources: state.sources,
                seen: state.seen,
                readable: &mut map_readable,
                unread: state.unread,
            };
            read_value(map_expr, AliasKind::Object, ctx, &mut sub);
            state.readable.extend(map_readable);
        }
        Expression::Identifier(id) => {
            lookup::read_ident(id.name.as_str(), offset, kind, ctx, state);
        }
        Expression::StaticMemberExpression(member) => {
            lookup::read_member(member, offset, kind, ctx, state);
        }
        _ => push_unread(state.unread, ctx, offset, state.field),
    }
}

pub(super) fn resolve_same_file_binding<'a>(
    mut value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
    sources: &mut Vec<ListSource>,
) -> Option<&'a Expression<'a>> {
    let source = of_include(value, ctx);
    if !source.names.is_empty() {
        sources.push(source);
    }
    value = unwrap_ts_wrappers(value);
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(id) = value {
        let name = id.name.as_str();
        if ctx.reassigned.contains(name) {
            return None;
        }
        let Some(bound) = ctx.bindings.get(name).copied() else {
            return Some(value);
        };
        if !seen.insert(name) {
            return None;
        }
        value = unwrap_ts_wrappers(bound);
    }
    Some(value)
}

pub(super) fn push_unread(
    unread: &mut Vec<UnreadVitestAlias>,
    ctx: &Ctx<'_, '_>,
    offset: u32,
    field: &'static str,
) {
    unread.push(UnreadVitestAlias {
        path: ctx.path.to_path_buf(),
        line: line_of(ctx, offset),
        offset,
        field,
    });
}

pub(super) fn line_of(ctx: &Ctx<'_, '_>, offset: u32) -> u32 {
    line_number(ctx.source, offset) as u32
}
