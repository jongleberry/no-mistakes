use super::super::ast_nav::{lookup_skipping, Property};
use super::{omitted_spread_starts, spread_omits_key, BrowserSetting, DeviceNames};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression};
use std::collections::{BTreeMap, BTreeSet};

pub fn read_browser_settings<'a>(
    object: &'a ObjectExpression<'a>,
    source: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
) -> (BrowserSetting, BrowserSetting) {
    let (use_base, use_id) = read_use_settings(object, source, bindings, devices);
    let direct_base = read_lookup(object, source, bindings, devices, "baseURL", true);
    let direct_id = read_lookup(object, source, bindings, devices, "testIdAttribute", true);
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
) -> (BrowserSetting, BrowserSetting) {
    let missing = omitted_spread_starts(object, "use", bindings, devices);
    match lookup_skipping(object, bindings, "use", &missing, &mut None) {
        Property::Absent => (BrowserSetting::Missing, BrowserSetting::Missing),
        Property::Unknown(_) | Property::Accessor(_) => {
            (BrowserSetting::unknown(), BrowserSetting::unknown())
        }
        Property::Value(property, _) => {
            let value = resolve_alias(&property.value, bindings);
            match unwrap_ts_wrappers(value) {
                Expression::ObjectExpression(use_object) => (
                    read_lookup(use_object, source, bindings, devices, "baseURL", false),
                    read_lookup(
                        use_object,
                        source,
                        bindings,
                        devices,
                        "testIdAttribute",
                        false,
                    ),
                ),
                expr if is_undefined(expr, bindings) => {
                    (BrowserSetting::Missing, BrowserSetting::Missing)
                }
                expr => {
                    let read = |key| {
                        let written = BTreeSet::new();
                        let mut seen = BTreeSet::new();
                        if spread_omits_key(expr, key, bindings, &written, devices, &mut seen) {
                            BrowserSetting::Missing
                        } else {
                            BrowserSetting::unknown()
                        }
                    };
                    (read("baseURL"), read("testIdAttribute"))
                }
            }
        }
    }
}

fn read_lookup<'a>(
    object: &'a ObjectExpression<'a>,
    source: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    devices: &DeviceNames,
    key: &str,
    direct_compat: bool,
) -> BrowserSetting {
    let missing = omitted_spread_starts(object, key, bindings, devices);
    match lookup_skipping(object, bindings, key, &missing, &mut None) {
        Property::Absent => BrowserSetting::Missing,
        Property::Unknown(_) | Property::Accessor(_) => BrowserSetting::unknown(),
        Property::Value(property, _) => {
            let value = unwrap_ts_wrappers(resolve_alias(&property.value, bindings));
            let undefined = is_undefined(value, bindings);
            if direct_compat {
                BrowserSetting::read_direct(value, source, undefined)
            } else {
                BrowserSetting::read(value, source, undefined)
            }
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
