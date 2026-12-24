use super::super::property_key_name;
use super::conditional;
use super::property_target_object;
use no_mistakes_playwright::playwright_config::DeviceNames;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::integration_tests) fn property_expression_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    match property_lookup_deep(object, name, bindings, &BTreeSet::new()) {
        PropertyLookup::Value(expression) => Some(expression),
        PropertyLookup::Missing
        | PropertyLookup::Invalidated(_)
        | PropertyLookup::OpaqueSpread(_) => None,
    }
}

pub(in crate::integration_tests) fn property_lookup_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    reassigned: &BTreeSet<String>,
) -> PropertyLookup<'a> {
    let mut seen = BTreeSet::new();
    let devices = DeviceNames::default();
    property_expression_deep_inner(
        object, name, bindings, reassigned, &devices, &mut seen, true,
    )
}

pub(in crate::integration_tests) fn property_lookup_literal_deep<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    reassigned: &BTreeSet<String>,
    devices: &DeviceNames,
) -> PropertyLookup<'a> {
    let mut seen = BTreeSet::new();
    property_expression_deep_inner(
        object, name, bindings, reassigned, devices, &mut seen, false,
    )
}

pub(in crate::integration_tests) enum PropertyLookup<'a> {
    Missing,
    Value(&'a Expression<'a>),
    Invalidated(usize),
    OpaqueSpread(Option<usize>),
}

fn property_expression_deep_inner<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    reassigned: &BTreeSet<String>,
    devices: &DeviceNames,
    seen: &mut BTreeSet<String>,
    unwrap_calls: bool,
) -> PropertyLookup<'a> {
    let mut found = PropertyLookup::Missing;
    let mut last_invalidated = None;
    for (index, property) in object.properties.iter().enumerate() {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key_name = property_key_name(&property.key);
                if property.key.is_computed() {
                    if key_name.is_none() {
                        last_invalidated = Some(index);
                        found = PropertyLookup::Invalidated(index);
                        continue;
                    }
                    if unwrap_calls {
                        continue;
                    }
                }
                if key_name.as_deref() == Some(name) {
                    last_invalidated = Some(index);
                    found = PropertyLookup::Value(&property.value);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let key_name = property_key_name(&property.key);
                if (property.key.is_computed() && key_name.is_none())
                    || key_name.as_deref() == Some(name)
                {
                    last_invalidated = Some(index);
                    found = PropertyLookup::Invalidated(index);
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(object) =
                    property_target_object(&spread.argument, bindings, seen, unwrap_calls)
                {
                    match property_expression_deep_inner(
                        object,
                        name,
                        bindings,
                        reassigned,
                        devices,
                        seen,
                        unwrap_calls,
                    ) {
                        PropertyLookup::Missing => {}
                        PropertyLookup::Value(expression) => {
                            last_invalidated = Some(index);
                            found = PropertyLookup::Value(expression);
                        }
                        PropertyLookup::Invalidated(_) => {
                            last_invalidated = Some(index);
                            found = PropertyLookup::Invalidated(index);
                        }
                        PropertyLookup::OpaqueSpread(_) => {
                            found = PropertyLookup::OpaqueSpread(last_invalidated);
                        }
                    }
                } else if conditional::spread_omits_key(
                    &spread.argument,
                    name,
                    bindings,
                    reassigned,
                    devices,
                    seen,
                ) {
                    continue;
                } else {
                    found = PropertyLookup::OpaqueSpread(last_invalidated);
                }
            }
        }
    }
    found
}
