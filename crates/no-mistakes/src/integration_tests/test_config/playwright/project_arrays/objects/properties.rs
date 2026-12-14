use super::{shared, Ctx, Options};
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::test_config::playwright::BrowserSetting;
use anyhow::Result;
use oxc_ast::ast::Expression;

fn is_undefined(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    value.is_void()
        || (value.is_undefined()
            && !ctx.bindings.contains_key("undefined")
            && !ctx.imports.contains_key("undefined")
            && !ctx.functions.contains_key("undefined"))
}

fn browser_bindings<'a, 'r>(
    ctx: &'r Ctx<'a, '_>,
) -> std::borrow::Cow<'r, super::super::ExprMap<'a>> {
    if ctx.reassigned.is_empty() {
        return std::borrow::Cow::Borrowed(&ctx.bindings);
    }
    let mut filtered = ctx.bindings.clone();
    filtered.retain(|name, _| !ctx.reassigned.contains(name));
    std::borrow::Cow::Owned(filtered)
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
            let bindings = browser_bindings(ctx);
            let value = shared::expression_value(value, bindings.as_ref());
            let object = match crate::codebase::ts_source::unwrap_ts_wrappers(value) {
                Expression::ObjectExpression(object) => Some(object),
                expr if is_undefined(expr, ctx) => {
                    options.browser_use = Some(Default::default());
                    return Ok(());
                }
                _ => None,
            };
            let read = |key| {
                let Some(object) = object else {
                    return BrowserSetting::Override(None);
                };
                match shared::property_lookup_literal_deep(
                    object,
                    key,
                    bindings.as_ref(),
                    &ctx.reassigned,
                ) {
                    shared::PropertyLookup::Missing => BrowserSetting::Missing,
                    shared::PropertyLookup::Invalidated(_)
                    | shared::PropertyLookup::OpaqueSpread(_) => BrowserSetting::Override(None),
                    shared::PropertyLookup::Value(expr) => {
                        let value = shared::expression_value(expr, bindings.as_ref());
                        let value = crate::codebase::ts_source::unwrap_ts_wrappers(value);
                        BrowserSetting::read(value, ctx.source, is_undefined(value, ctx))
                    }
                }
            };
            options.browser_use = Some((read("baseURL"), read("testIdAttribute")));
            return Ok(());
        }
        Some("baseURL") | Some("testIdAttribute") => {
            let bindings = browser_bindings(ctx);
            let value = shared::expression_value(value, bindings.as_ref());
            let value = crate::codebase::ts_source::unwrap_ts_wrappers(value);
            let literal = Some(BrowserSetting::read(
                value,
                ctx.source,
                is_undefined(value, ctx),
            ));
            if name == Some("baseURL") {
                options.base_url = literal;
            } else {
                options.test_id_attribute = literal;
            }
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
            options.directory_unknown = false;
            let directory = shared::required_string(value, ctx.source, "testDir");
            options.directory_error = directory.as_ref().err().map(ToString::to_string);
            options.test_dir = directory.ok();
        }
        Some("testMatch") => {
            options.test_match = Some(Patterns::parse(
                value,
                ctx.source,
                ctx.path,
                "testMatch",
                property_start,
            ));
        }
        Some("testIgnore") => {
            options.test_ignore = Some(Patterns::parse(
                value,
                ctx.source,
                ctx.path,
                "testIgnore",
                property_start,
            ));
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn obscure_selection(options: &mut Options, ctx: &Ctx<'_, '_>, span: oxc_span::Span) {
    // An opaque spread cannot prove that an earlier invalid directory was replaced.
    options.directory_unknown = true;
    options.browser_use = Some((BrowserSetting::unknown(), BrowserSetting::unknown()));
    options.base_url = Some(BrowserSetting::unknown());
    options.test_id_attribute = Some(BrowserSetting::unknown());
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

pub(super) fn merge_options(base: &mut Options, next: Options) {
    base.deadlines.overlay(next.deadlines);
    if next.base_url.is_some() {
        base.base_url = next.base_url;
    }
    if next.test_id_attribute.is_some() {
        base.test_id_attribute = next.test_id_attribute;
    }
    if next.browser_use.is_some() {
        base.browser_use = next.browser_use;
    }
    if next.name.is_some() {
        base.name = next.name;
    }
    if next.test_dir.is_some()
        || next.directory_accessor.is_some()
        || next.directory_error.is_some()
    {
        base.directory_accessor = next.directory_accessor;
        base.directory_error = next.directory_error;
        base.test_dir = next.test_dir;
        base.directory_unknown = next.directory_unknown;
    } else {
        base.directory_unknown |= next.directory_unknown;
    }
    if next.test_match.is_some() {
        base.test_match = next.test_match;
    }
    if next.test_ignore.is_some() {
        base.test_ignore = next.test_ignore;
    }
}
