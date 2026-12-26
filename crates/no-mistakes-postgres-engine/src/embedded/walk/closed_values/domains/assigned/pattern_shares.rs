//! Inline literal destructuring shares: the object behind `{ inner: copy }
//! = { inner }` is the one behind `inner`, and `[copy] = [options]` the one
//! behind `options`, exactly as the walk-order alias edges record them.

use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::{ArrayExpression, ObjectExpression};
use oxc_ast::ast::{ArrayExpressionElement as Element, ObjectPropertyKind as Property};

fn collect_elements_shared(elements: &[Element<'_>], out: &mut Vec<String>) {
    for element in elements {
        match element {
            Element::SpreadElement(spread) => collect_shared(&spread.argument, out),
            Element::Elision(_) => {}
            _ => {
                if let Some(value) = element.as_expression() {
                    collect_shared(value, out);
                }
            }
        }
    }
}

fn has_spread(elements: &[Element<'_>]) -> bool {
    elements
        .iter()
        .any(|element| matches!(element, Element::SpreadElement(_)))
}

/// The name a binding position assigns plus what its default may supply: a
/// defaulted binding evaluates the default only when the source position is
/// absent, so the name may hold either object — both join its shares.
fn defaulted_binding<'p>(
    pattern: &'p oxc_ast::ast::BindingPattern<'_>,
) -> Option<(&'p str, Vec<String>)> {
    use oxc_ast::ast::BindingPattern as Pattern;
    match pattern {
        Pattern::BindingIdentifier(local) => Some((local.name.as_str(), Vec::new())),
        Pattern::AssignmentPattern(default) => {
            let Pattern::BindingIdentifier(local) = &default.left else {
                return None;
            };
            let mut shared = Vec::new();
            collect_shared(&default.right, &mut shared);
            Some((local.name.as_str(), shared))
        }
        _ => None,
    }
}

pub(super) fn note_array_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ArrayPattern<'_>,
    array: &ArrayExpression<'_>,
) {
    // A spread expands to an unknown number of elements, so no position at
    // or after one matches exactly: the name may bind what any element
    // holds. Positions before every spread still match exactly.
    let spreaded = has_spread(&array.elements);
    for (index, element) in pattern.elements.iter().enumerate() {
        let Some((local, mut shared)) = element.as_binding_pattern().and_then(defaulted_binding)
        else {
            continue;
        };
        let unknowable = array
            .elements
            .iter()
            .take(index + 1)
            .any(|element| matches!(element, Element::SpreadElement(_)));
        if unknowable {
            collect_elements_shared(&array.elements, &mut shared);
        } else if let Some(element) = array.elements.get(index) {
            if let Some(value) = element.as_expression() {
                collect_shared(value, &mut shared);
            }
        }
        for source in shared {
            scan.note_share(local, &source);
        }
    }
    // A rest binding collects the positions past the named ones into a new
    // array whose elements alias what the source holds there — exactly the
    // sharing an element binding records, one position removed.
    let Some(rest) = &pattern.rest else { return };
    let mut shared = Vec::new();
    if spreaded {
        collect_elements_shared(&array.elements, &mut shared);
    } else {
        let start = pattern.elements.len().min(array.elements.len());
        collect_elements_shared(&array.elements[start..], &mut shared);
    }
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}

pub(super) fn note_object_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    object: &ObjectExpression<'_>,
) {
    for property in &pattern.properties {
        let Some((local, key)) =
            defaulted_binding(&property.value).map(|pair| (pair, &property.key))
        else {
            continue;
        };
        let (local, mut shared) = local;
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(key) else {
            continue;
        };
        // The last direct property of the key supplies the value unless a
        // spread after it overrides it, so the spread's possible sources
        // join exactly as the direct value's do. Without a direct property
        // every spread may supply the key.
        let direct = object
            .properties
            .iter()
            .enumerate()
            .rev()
            .find_map(|(pos, candidate)| {
                let Property::ObjectProperty(candidate) = candidate else {
                    return None;
                };
                match no_mistakes_ts_facts::ast::property_key_name(&candidate.key) {
                    Some(name) if name == key => Some((pos, &candidate.value)),
                    _ => None,
                }
            });
        if let Some((_, value)) = direct {
            collect_shared(value, &mut shared);
        }
        let after = direct.map_or(0, |(pos, _)| pos + 1);
        for candidate in object.properties.iter().skip(after) {
            if let Property::SpreadProperty(spread) = candidate {
                collect_shared(&spread.argument, &mut shared);
            }
        }
        for source in shared {
            scan.note_share(local, &source);
        }
    }
    // An object rest collects the remaining keys into a new object whose
    // values alias what the source holds: which keys survive is unproven,
    // so every property's and spread's sources may be among them.
    let Some(rest) = &pattern.rest else { return };
    let mut shared = Vec::new();
    for candidate in &object.properties {
        match candidate {
            Property::ObjectProperty(candidate) => collect_shared(&candidate.value, &mut shared),
            Property::SpreadProperty(spread) => collect_shared(&spread.argument, &mut shared),
            Property::MethodProperty(_) => {}
        }
    }
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}
