use super::{shared, Ctx, Options};
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::test_config::deadlines;
use anyhow::Result;
use oxc_ast::ast::Expression;

mod browser;
mod merge;
pub(super) use browser::unreadable;
pub(super) use merge::merge_options;

fn is_undefined(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    value.is_void()
        || (value.is_undefined()
            && !ctx.reassigned.contains("undefined")
            && !ctx.bindings.contains_key("undefined")
            && !ctx.imports.contains_key("undefined")
            && !ctx.functions.contains_key("undefined"))
}

pub(super) fn merge_property(
    options: &mut Options,
    name: Option<&str>,
    value: &Expression<'_>,
    property_start: u32,
    ctx: &Ctx<'_, '_>,
) -> Result<()> {
    if name == Some("timeout") {
        options.deadlines.case = Some(deadlines::declaration(value, ctx.path));
    }
    match name {
        Some("use") => {
            browser::merge_use(options, value, property_start, ctx);
            return Ok(());
        }
        Some("baseURL") | Some("testIdAttribute") => {
            browser::merge_direct(options, name.unwrap_or_default(), value, ctx);
            return Ok(());
        }
        _ => {}
    }
    let value = shared::expression_value(value, &ctx.bindings);
    match name {
        Some("name") => options.name = shared::optional_string(value, ctx.source),
        Some("testDir") => {
            // A later spread or declaration can replace an unreadable directory.
            options.directory_accessor = None;
            // Only imported modules are in the active import stack. A local
            // dynamic testDir must still give the caller its strict diagnostic.
            options.directory_unknown = ctx.seen.contains(ctx.path)
                && matches!(value, Expression::Identifier(id) if ctx.reassigned.contains(id.name.as_str()));
            let directory = shared::required_string(value, ctx.source, "testDir");
            options.directory_error = directory.as_ref().err().map(ToString::to_string);
            options.test_dir = directory.ok();
        }
        Some("testMatch") => {
            options.test_match_defined = true;
            options.test_match = (!is_undefined(value, ctx))
                .then(|| Patterns::parse(value, ctx.source, ctx.path, "testMatch", property_start));
        }
        Some("testIgnore") => {
            options.test_ignore_defined = true;
            options.test_ignore = (!is_undefined(value, ctx)).then(|| {
                Patterns::parse(value, ctx.source, ctx.path, "testIgnore", property_start)
            });
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn obscure_selection(options: &mut Options, ctx: &Ctx<'_, '_>, span: oxc_span::Span) {
    // An opaque spread cannot prove that an earlier invalid directory was replaced.
    options.directory_unknown = true;
    let offset = span.start as usize;
    options.browser_use = Some((
        unreadable("baseURL", ctx, offset),
        unreadable("testIdAttribute", ctx, offset),
    ));
    options.base_url = Some(unreadable("baseURL", ctx, offset));
    options.test_id_attribute = Some(unreadable("testIdAttribute", ctx, offset));
    options.test_match = Some(Patterns::opaque_spread(
        span,
        ctx.source,
        ctx.path,
        "testMatch",
    ));
    options.test_ignore = Some(Patterns::opaque_spread(
        span,
        ctx.source,
        ctx.path,
        "testIgnore",
    ));
}
