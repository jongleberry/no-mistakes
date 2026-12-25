use super::super::ast_nav::{lookup_skipping, Property};
use super::super::types::UnreadableBrowserSetting;
use super::{
    omitted_spread_starts, project_use_urls, spread_omits_key, supplied_urls, written_urls,
    BrowserSetting, DeviceNames,
};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

fn unreadable(
    key: &'static str,
    path: &Path,
    source: &str,
    offset: u32,
    written_urls: Vec<String>,
) -> BrowserSetting {
    BrowserSetting::Unknown(Arc::new(UnreadableBrowserSetting {
        key,
        file: path.to_path_buf(),
        line: byte_offset_to_line(source, offset as usize),
        written_urls,
    }))
}

pub fn read_browser_settings<'a>(
    object: &'a ObjectExpression<'a>,
    source: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
    path: &Path,
) -> (BrowserSetting, BrowserSetting) {
    let (use_base, use_id) = read_use_settings(object, source, bindings, devices, path);
    let direct_base = read_lookup(object, source, bindings, devices, "baseURL", None, path);
    let direct_id = read_lookup(
        object,
        source,
        bindings,
        devices,
        "testIdAttribute",
        None,
        path,
    );
    (
        use_base.combine(Some(direct_base)),
        use_id.combine(Some(direct_id)),
    )
}

fn read_use_settings<'a>(
    object: &'a ObjectExpression<'a>,
    source: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
    path: &Path,
) -> (BrowserSetting, BrowserSetting) {
    let missing = omitted_spread_starts(object, "use", bindings, devices);
    match lookup_skipping(object, bindings, "use", &missing, &mut None) {
        Property::Absent => (BrowserSetting::Missing, BrowserSetting::Missing),
        Property::Unknown(span) | Property::Accessor(span) => {
            // A project spread can supply the whole `use`: the origins it
            // spells out stay recorded, so a spec with that absolute URL does
            // not lose its match without a warning.
            let use_urls = |key: &'static str| {
                scan_spreads(object, |spread| project_use_urls(spread, key, bindings))
            };
            let read = |key: &'static str| unreadable(key, path, source, span.start, use_urls(key));
            (read("baseURL"), read("testIdAttribute"))
        }
        Property::Value(property, _) => {
            let value = resolve_alias(&property.value, bindings);
            match unwrap_ts_wrappers(value) {
                Expression::ObjectExpression(use_object) => (
                    read_lookup(
                        use_object,
                        source,
                        bindings,
                        devices,
                        "baseURL",
                        Some(value),
                        path,
                    ),
                    read_lookup(
                        use_object,
                        source,
                        bindings,
                        devices,
                        "testIdAttribute",
                        Some(value),
                        path,
                    ),
                ),
                expr if is_undefined(expr, bindings) => {
                    (BrowserSetting::Missing, BrowserSetting::Missing)
                }
                expr => {
                    let read = |key: &'static str| {
                        let written = BTreeSet::new();
                        let mut seen = BTreeSet::new();
                        if spread_omits_key(expr, key, bindings, &written, devices, true, &mut seen)
                        {
                            BrowserSetting::Missing
                        } else {
                            let urls = supplied_urls(expr, key, bindings);
                            unreadable(key, path, source, expr.span().start, urls)
                        }
                    };
                    (read("baseURL"), read("testIdAttribute"))
                }
            }
        }
    }
}

// What the opaque spreads of the object spell out, through `collect`: a
// spread cannot be proven not to carry the setting, so the origins it writes
// stay origins of the app.
fn scan_spreads<'a>(
    object: &'a ObjectExpression<'a>,
    collect: impl Fn(&'a Expression<'a>) -> Vec<String>,
) -> Vec<String> {
    let mut urls: Vec<String> = object
        .properties
        .iter()
        .filter_map(|property| match property {
            oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
            _ => None,
        })
        .flat_map(collect)
        .collect();
    urls.sort();
    urls.dedup();
    urls
}

fn read_lookup<'a>(
    object: &'a ObjectExpression<'a>,
    source: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
    key: &'static str,
    // The whole `use` value, or `None` for the direct compatibility fields.
    used: Option<&'a Expression<'a>>,
    path: &Path,
) -> BrowserSetting {
    let missing = omitted_spread_starts(object, key, bindings, devices);
    match lookup_skipping(object, bindings, key, &missing, &mut None) {
        Property::Absent => BrowserSetting::Missing,
        Property::Unknown(span) | Property::Accessor(span) => {
            let urls = used.map_or_else(
                || scan_spreads(object, |spread| supplied_urls(spread, key, bindings)),
                |used| supplied_urls(used, key, bindings),
            );
            unreadable(key, path, source, span.start, urls)
        }
        Property::Value(property, _) => {
            let value = unwrap_ts_wrappers(resolve_alias(&property.value, bindings));
            let undefined = is_undefined(value, bindings);
            let setting = if used.is_none() {
                BrowserSetting::read_direct(value, source, undefined)
            } else {
                BrowserSetting::read(value, source, undefined)
            };
            // A present but unreadable value (such as `process.env.BASE_URL`)
            // is unknown with the value's own line.
            if matches!(setting, BrowserSetting::Override(None)) {
                let urls = written_urls(value, bindings);
                return unreadable(key, path, source, property.value.span().start, urls);
            }
            setting
        }
    }
}

fn resolve_alias<'a>(
    mut expression: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(id) = unwrap_ts_wrappers(expression) {
        let name = id.name.as_str();
        if !seen.insert(name) {
            break;
        }
        let Some(next) = bindings.get(name) else {
            break;
        };
        expression = next;
    }
    expression
}

fn is_undefined(expression: &Expression<'_>, bindings: &BTreeMap<String, &Expression<'_>>) -> bool {
    expression.is_void() || (expression.is_undefined() && !bindings.contains_key("undefined"))
}
