use super::{
    push_unread, read_map, resolve_same_file_binding, Ctx, Expression, ListSource,
    ObjectPropertyKind,
};
use crate::integration_tests::test_config::vitest::options::{AliasFind, AliasSite, AliasTarget};
use crate::integration_tests::test_config::vitest::project_arrays::objects::spread_keys;
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;
use oxc_ast::ast::{ObjectExpression, SpreadElement};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ResolveOut {
    pub(super) readable: Vec<(AliasFind, AliasTarget)>,
    pub(super) unread: Vec<UnreadVitestAlias>,
    pub(super) site: Option<AliasSite>,
}

pub(super) fn read_resolve(
    resolve: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
    seen: &mut BTreeSet<u32>,
    out: &mut ResolveOut,
) {
    if !seen.insert(resolve.span.start) {
        push_unread(&mut out.unread, ctx, resolve.span.start, "resolve");
        return;
    }
    for field in &resolve.properties {
        read_resolve_field(field, ctx, sources, seen, out);
    }
    seen.remove(&resolve.span.start);
}

fn read_resolve_field(
    field: &ObjectPropertyKind<'_>,
    ctx: &mut Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
    seen: &mut BTreeSet<u32>,
    out: &mut ResolveOut,
) {
    match field {
        ObjectPropertyKind::ObjectProperty(field) => match field.key.static_name() {
            Some(name) if name == "alias" => {
                let (aliases, alias_site) = read_map(&field.value, "resolve.alias", ctx, sources);
                out.readable = aliases.readable;
                out.unread = aliases.unread;
                out.site = alias_site;
            }
            None => push_unread(&mut out.unread, ctx, field.span.start, "resolve"),
            Some(_) => {}
        },
        ObjectPropertyKind::SpreadProperty(spread) => {
            read_resolve_spread(spread, ctx, sources, seen, out);
        }
        ObjectPropertyKind::MethodProperty(method) => match method.key.static_name() {
            Some(name) if name == "alias" => {
                push_unread(&mut out.unread, ctx, method.span.start, "resolve.alias");
            }
            None => push_unread(&mut out.unread, ctx, method.span.start, "resolve"),
            Some(_) => {}
        },
    }
}

fn read_resolve_spread(
    spread: &SpreadElement<'_>,
    ctx: &mut Ctx<'_, '_>,
    sources: &mut Vec<ListSource>,
    seen: &mut BTreeSet<u32>,
    out: &mut ResolveOut,
) {
    if let Some(Expression::ObjectExpression(nested)) =
        resolve_same_file_binding(&spread.argument, ctx, sources)
    {
        read_resolve(nested, ctx, sources, seen, out);
    } else if spread_keys::may_set(&spread.argument, &["alias"], &ctx.bindings) {
        push_unread(&mut out.unread, ctx, spread.span.start, "resolve");
    }
}
