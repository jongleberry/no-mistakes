use super::{shared, unwrap_ts_wrappers, BTreeSet, Ctx, Expression};

pub(in crate::integration_tests::test_config::vitest::project_arrays::objects) fn resolve_element_string(
    e: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Option<String> {
    shared::optional_string(resolve_element_expr(e, ctx)?, ctx.source)
}

pub(super) fn resolve_element_expr<'a>(
    mut cursor: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<&'a Expression<'a>> {
    cursor = unwrap_ts_wrappers(cursor);
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(id) = cursor {
        let name = id.name.as_str();
        if ctx.reassigned.contains(name) || !seen.insert(name.to_string()) {
            return None;
        }
        cursor = unwrap_ts_wrappers(ctx.bindings.get(name).copied()?);
    }
    Some(cursor)
}
