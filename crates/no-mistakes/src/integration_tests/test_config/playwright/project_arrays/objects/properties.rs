use super::{shared, Ctx, Options};
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::test_config::playwright::BrowserSetting;
use anyhow::Result;
use no_mistakes_playwright::playwright_config::{spread_omits_key, DeviceNames};
use oxc_ast::ast::Expression;

mod merge;
pub(super) use merge::merge_options;

fn is_undefined(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    value.is_void()
        || (value.is_undefined()
            && !ctx.reassigned.contains("undefined")
            && !ctx.bindings.contains_key("undefined")
            && !ctx.imports.contains_key("undefined")
            && !ctx.functions.contains_key("undefined"))
}

fn filtered_bindings<'a, 'r>(
    bindings: &'r super::ExprMap<'a>,
    written: &std::collections::BTreeSet<String>,
) -> std::borrow::Cow<'r, super::ExprMap<'a>> {
    if written.is_empty() {
        return std::borrow::Cow::Borrowed(bindings);
    }
    let mut filtered = bindings.clone();
    filtered.retain(|name, _| !written.contains(name));
    std::borrow::Cow::Owned(filtered)
}

fn resolve_browser_value<'a>(
    expr: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> (&'a Expression<'a>, bool) {
    let mut seen = std::collections::BTreeSet::new();
    let mut current = expr;
    while let Expression::Identifier(id) = crate::codebase::ts_source::unwrap_ts_wrappers(current) {
        let name = id.name.as_str();
        if !seen.insert(name) {
            break;
        }
        let Some(bound) = ctx.bindings.get(name).copied() else {
            break;
        };
        if ctx.is_module_binding(name, bound) {
            if let Some(m) = ctx.module {
                if m.reassigned.contains(name) {
                    return (current, true);
                }
                let bindings = filtered_bindings(m.bindings, m.reassigned);
                return (shared::expression_value(bound, bindings.as_ref()), true);
            }
        }
        if ctx.reassigned.contains(name) {
            return (current, false);
        }
        current = bound;
    }
    (current, false)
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
            let (value, in_module) = resolve_browser_value(value, ctx);
            let object = match crate::codebase::ts_source::unwrap_ts_wrappers(value) {
                Expression::ObjectExpression(object) => Some(object),
                expr if is_undefined(expr, ctx) => {
                    options.browser_use = Some(Default::default());
                    return Ok(());
                }
                _ => None,
            };
            let (bindings, written) = match in_module.then_some(ctx.module).flatten() {
                Some(m) => (filtered_bindings(m.bindings, m.reassigned), m.reassigned),
                None => (
                    filtered_bindings(&ctx.bindings, &ctx.reassigned),
                    &ctx.reassigned,
                ),
            };
            let mut devices = DeviceNames::default();
            for (local, import) in &ctx.imports {
                devices.bind(local, &import.source, &import.imported);
            }
            let read = |key| {
                let bindings = bindings.as_ref();
                let Some(object) = object else {
                    let mut seen = std::collections::BTreeSet::new();
                    return if spread_omits_key(value, key, bindings, written, &devices, &mut seen) {
                        BrowserSetting::Missing
                    } else {
                        BrowserSetting::Override(None)
                    };
                };
                match shared::property_lookup_literal_deep(object, key, bindings, written, &devices)
                {
                    shared::PropertyLookup::Missing => BrowserSetting::Missing,
                    shared::PropertyLookup::Invalidated(_)
                    | shared::PropertyLookup::OpaqueSpread(_) => BrowserSetting::Override(None),
                    shared::PropertyLookup::Value(expr) => {
                        let resolved = if in_module {
                            shared::expression_value(expr, bindings)
                        } else {
                            resolve_browser_value(expr, ctx).0
                        };
                        let value = crate::codebase::ts_source::unwrap_ts_wrappers(resolved);
                        BrowserSetting::read(value, ctx.source, is_undefined(value, ctx))
                    }
                }
            };
            options.browser_use = Some((read("baseURL"), read("testIdAttribute")));
            return Ok(());
        }
        Some("baseURL") | Some("testIdAttribute") => {
            let (value, _) = resolve_browser_value(value, ctx);
            let value = crate::codebase::ts_source::unwrap_ts_wrappers(value);
            let literal = Some(BrowserSetting::read_direct(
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
