use super::{shared, Ctx, Options};
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::test_config::playwright::BrowserSetting;
use anyhow::Result;
use oxc_ast::ast::Expression;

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
    let value = shared::expression_value(value, &ctx.bindings);
    match name {
        Some("use") => {
            let object = match crate::codebase::ts_source::unwrap_ts_wrappers(value) {
                Expression::ObjectExpression(object) => Some(object),
                _ => None,
            };
            let read = |key| {
                let Some(object) = object else {
                    return BrowserSetting::Override(None);
                };
                match shared::property_lookup_deep(object, key, &ctx.bindings) {
                    shared::PropertyLookup::Missing => BrowserSetting::Inherit,
                    shared::PropertyLookup::Invalidated(_) => BrowserSetting::Override(None),
                    shared::PropertyLookup::Value(expr) => {
                        let value = shared::expression_value(expr, &ctx.bindings);
                        BrowserSetting::Override(shared::optional_string(
                            crate::codebase::ts_source::unwrap_ts_wrappers(value),
                            ctx.source,
                        ))
                    }
                }
            };
            options.browser_use = Some((read("baseURL"), read("testIdAttribute")));
        }
        Some("name") => options.name = shared::optional_string(value, ctx.source),
        Some("testDir") => {
            options.test_dir = Some(shared::required_string(value, ctx.source, "testDir")?);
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
