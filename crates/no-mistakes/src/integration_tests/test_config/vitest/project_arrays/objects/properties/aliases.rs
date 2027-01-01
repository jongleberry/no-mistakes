use super::super::config_root::is_undefined;
use super::super::pattern_arrays::sources::of_include;
use super::{shared, Ctx, Expression, ObjectPropertyKind};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::test_config::vitest::options::VitestAliases;
use crate::integration_tests::test_config::vitest::ListSource;
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::PathBuf;

mod entries;
mod resolve;

pub(super) type AliasRead = (VitestAliases, Option<(PathBuf, u32)>);

pub(super) fn read(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> AliasRead {
    let line = line_of(ctx, value.span().start);
    let Some(resolved) = resolve_same_file_binding(value, ctx, sources) else {
        return (
            VitestAliases::unknown_at(ctx.path.to_path_buf(), line, "resolve"),
            None,
        );
    };
    if is_undefined(resolved, ctx) {
        return (VitestAliases::empty_vite(), None);
    }
    let Expression::ObjectExpression(resolve) = resolved else {
        return (
            VitestAliases::unknown_at(ctx.path.to_path_buf(), line, "resolve"),
            None,
        );
    };
    let mut out = resolve::ResolveOut::default();
    let mut seen = BTreeSet::new();
    resolve::read_resolve(resolve, ctx, sources, &mut seen, &mut out);
    let site = out.site.or(Some((ctx.path.to_path_buf(), line)));
    (VitestAliases::from_read(out.readable, out.unread), site)
}

pub(super) fn read_map(
    value: &Expression<'_>,
    field: &'static str,
    ctx: &Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
) -> AliasRead {
    let line = line_of(ctx, value.span().start);
    let site = Some((ctx.path.to_path_buf(), line));
    let Some(resolved) = resolve_same_file_binding(value, ctx, sources) else {
        return (
            VitestAliases::unknown_at(ctx.path.to_path_buf(), line, field),
            site,
        );
    };
    if is_undefined(resolved, ctx) {
        return (VitestAliases::empty_vite(), site);
    }
    let mut readable = Vec::new();
    let mut unread = Vec::new();
    let mut seen = BTreeSet::new();
    match resolved {
        Expression::ObjectExpression(map) => {
            entries::read_object(
                map,
                field,
                ctx,
                sources,
                &mut seen,
                &mut readable,
                &mut unread,
            );
        }
        Expression::ArrayExpression(list) => {
            entries::read_array(
                list,
                field,
                ctx,
                sources,
                &mut seen,
                &mut readable,
                &mut unread,
            );
        }
        _ => push_unread(&mut unread, ctx, value.span().start, field),
    }
    (VitestAliases::from_read(readable, unread), site)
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
        field,
    });
}

fn line_of(ctx: &Ctx<'_, '_>, offset: u32) -> u32 {
    line_number(ctx.source, offset) as u32
}
