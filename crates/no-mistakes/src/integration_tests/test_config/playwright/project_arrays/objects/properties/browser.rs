use super::is_undefined;
use crate::integration_tests::test_config::playwright::BrowserSetting;
use crate::integration_tests::test_config::playwright::Options;
use crate::integration_tests::test_config::shared;
use crate::integration_tests::test_config::shared_project_arrays::{Context as Ctx, ExprMap};
use no_mistakes_playwright::playwright_config::{
    spread_omits_key, written_urls, DeviceNames, UnreadableBrowserSetting,
};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::sync::Arc;

pub(crate) fn property_offset(
    object: &oxc_ast::ast::ObjectExpression<'_>,
    index: usize,
    fallback: u32,
) -> usize {
    object
        .properties
        .get(index)
        .map(|property| property.span().start as usize)
        .unwrap_or(fallback as usize)
}

pub(crate) fn unreadable(key: &'static str, ctx: &Ctx<'_, '_>, offset: usize) -> BrowserSetting {
    unreadable_with(key, ctx, offset, Vec::new())
}

fn unreadable_with(
    key: &'static str,
    ctx: &Ctx<'_, '_>,
    offset: usize,
    written_urls: Vec<String>,
) -> BrowserSetting {
    BrowserSetting::Unknown(Arc::new(UnreadableBrowserSetting {
        key,
        file: ctx.path.to_path_buf(),
        line: byte_offset_to_line(ctx.source, offset),
        written_urls,
    }))
}

// A `read`/`read_direct` outcome that stayed unreadable gains the value's own
// provenance; readable and inheriting outcomes pass through.
fn with_value_provenance<'a>(
    setting: BrowserSetting,
    key: &'static str,
    value: &'a Expression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
) -> BrowserSetting {
    if matches!(setting, BrowserSetting::Override(None)) {
        let urls = written_urls(value, bindings);
        unreadable_with(key, ctx, value.span().start as usize, urls)
    } else {
        setting
    }
}

fn filtered_bindings<'a, 'r>(
    bindings: &'r ExprMap<'a>,
    written: &std::collections::BTreeSet<String>,
) -> std::borrow::Cow<'r, ExprMap<'a>> {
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

pub(super) fn merge_use(
    options: &mut Options,
    value: &Expression<'_>,
    property_start: u32,
    ctx: &Ctx<'_, '_>,
) {
    let (value, in_module) = resolve_browser_value(value, ctx);
    let object = match crate::codebase::ts_source::unwrap_ts_wrappers(value) {
        Expression::ObjectExpression(object) => Some(object),
        expr if is_undefined(expr, ctx) => {
            options.browser_use = Some(Default::default());
            return;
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
        let unreadable = |offset| unreadable_with(key, ctx, offset, written_urls(value, bindings));
        let Some(object) = object else {
            let mut seen = std::collections::BTreeSet::new();
            return if spread_omits_key(value, key, bindings, written, &devices, &mut seen) {
                BrowserSetting::Missing
            } else {
                unreadable(value.span().start as usize)
            };
        };
        match shared::property_lookup_literal_deep(object, key, bindings, written, &devices) {
            shared::PropertyLookup::Missing => BrowserSetting::Missing,
            // The lookup reports property positions within the object
            // it walked; map back to the property's span when it is in
            // range, falling back to the `use` property itself.
            shared::PropertyLookup::Invalidated(index) => {
                unreadable(property_offset(object, index, property_start))
            }
            shared::PropertyLookup::OpaqueSpread(index) => {
                let offset = index
                    .map(|index| property_offset(object, index, property_start))
                    .unwrap_or(property_start as usize);
                unreadable(offset)
            }
            shared::PropertyLookup::Value(expr) => {
                let resolved = if in_module {
                    shared::expression_value(expr, bindings)
                } else {
                    resolve_browser_value(expr, ctx).0
                };
                let value = crate::codebase::ts_source::unwrap_ts_wrappers(resolved);
                with_value_provenance(
                    BrowserSetting::read(value, ctx.source, is_undefined(value, ctx)),
                    key,
                    value,
                    ctx,
                    bindings,
                )
            }
        }
    };
    options.browser_use = Some((read("baseURL"), read("testIdAttribute")));
}

pub(super) fn merge_direct(
    options: &mut Options,
    name: &str,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) {
    let (value, _) = resolve_browser_value(value, ctx);
    let value = crate::codebase::ts_source::unwrap_ts_wrappers(value);
    let literal = Some(with_value_provenance(
        BrowserSetting::read_direct(value, ctx.source, is_undefined(value, ctx)),
        if name == "baseURL" {
            "baseURL"
        } else {
            "testIdAttribute"
        },
        value,
        ctx,
        &ctx.bindings,
    ));
    if name == "baseURL" {
        options.base_url = literal;
    } else {
        options.test_id_attribute = literal;
    }
}
