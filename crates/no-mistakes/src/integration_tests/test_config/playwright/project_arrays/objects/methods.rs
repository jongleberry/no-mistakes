use super::properties::unreadable;
use super::{Ctx, Options};
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::types::DeadlineUnknownReason;
use oxc_ast::ast::{ObjectMethodKind, PropertyKey};
use oxc_span::Span;

pub(super) fn apply_method_property(
    key: &PropertyKey<'_>,
    span: Span,
    kind: ObjectMethodKind,
    options: &mut Options,
    ctx: &Ctx<'_, '_>,
) {
    let warning = |name| {
        Some(
            crate::codebase::playwright_facts::test_patterns::Patterns::opaque_spread(
                span, ctx.source, ctx.path, name,
            ),
        )
    };
    let key_name = crate::ast::property_key_name(key);
    match key_name.as_deref() {
        Some("testMatch") => options.test_match = warning("testMatch"),
        Some("testIgnore") => options.test_ignore = warning("testIgnore"),
        Some("testDir") => {
            options.directory_unknown = false;
            options.test_dir = None;
            options.directory_error = None;
            options.directory_accessor = Some(ctx.path.to_owned());
        }
        Some("name") => {
            options.name_defined = true;
            options.name = None;
        }
        Some("dependencies") => options.dependencies = Some(vec![None]),
        Some("use") => {
            let offset = span.start as usize;
            options
                .storage_state
                .set(unreadable("storageState", ctx, offset));
            options.browser_use = Some((
                unreadable("baseURL", ctx, offset),
                unreadable("testIdAttribute", ctx, offset),
            ));
        }
        Some("baseURL") => options.base_url = Some(unreadable("baseURL", ctx, span.start as usize)),
        Some("testIdAttribute") => {
            options.test_id_attribute =
                Some(unreadable("testIdAttribute", ctx, span.start as usize));
        }
        None if key.is_computed() => super::properties::obscure_selection(options, ctx, span),
        _ => {}
    }
    if kind != ObjectMethodKind::Method && key_name.as_deref() == Some("timeout") {
        options.deadlines.case = Some(deadlines::unknown(
            DeadlineUnknownReason::Accessor,
            ctx.path,
            Some(span),
        ));
    }
}
