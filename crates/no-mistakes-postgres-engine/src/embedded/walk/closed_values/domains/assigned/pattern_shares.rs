//! Inline literal destructuring shares: the object behind `{ inner: copy }
//! = { inner }` is the one behind `inner`, and `[copy] = [options]` the one
//! behind `options`, exactly as the walk-order alias edges record them.

use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::{ArrayExpression, ObjectExpression};

pub(super) fn note_array_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ArrayPattern<'_>,
    array: &ArrayExpression<'_>,
) {
    use oxc_ast::ast::ArrayExpressionElement as Element;
    for (index, element) in pattern.elements.iter().enumerate() {
        let Some(oxc_ast::ast::BindingPattern::BindingIdentifier(local)) =
            element.as_binding_pattern()
        else {
            continue;
        };
        let mut shared = Vec::new();
        // A spread at or before the binding's position expands to an unknown
        // number of elements, so no position after it matches exactly: the
        // name may bind what any element holds.
        let spreaded = array
            .elements
            .iter()
            .take(index + 1)
            .any(|element| matches!(element, Element::SpreadElement(_)));
        if spreaded {
            for element in &array.elements {
                match element {
                    Element::SpreadElement(spread) => {
                        collect_shared(&spread.argument, &mut shared);
                    }
                    Element::Elision(_) => {}
                    _ => {
                        if let Some(value) = element.as_expression() {
                            collect_shared(value, &mut shared);
                        }
                    }
                }
            }
        } else if let Some(element) = array.elements.get(index) {
            // Positions before any spread match exactly; a spread here is
            // already covered by the unknowable-positions branch above.
            if let Some(value) = element.as_expression() {
                collect_shared(value, &mut shared);
            }
        }
        for source in shared {
            scan.note_share(local.name.as_str(), &source);
        }
    }
}

pub(super) fn note_object_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    object: &ObjectExpression<'_>,
) {
    for property in &pattern.properties {
        let (oxc_ast::ast::BindingPattern::BindingIdentifier(local), key) =
            (&property.value, &property.key)
        else {
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(key) else {
            continue;
        };
        let value = object.properties.iter().rev().find_map(|candidate| {
            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(candidate) = candidate else {
                return None;
            };
            match no_mistakes_ts_facts::ast::property_key_name(&candidate.key) {
                Some(name) if name == key => {}
                _ => return None,
            }
            Some(&candidate.value)
        });
        let mut shared = Vec::new();
        if let Some(value) = value {
            collect_shared(value, &mut shared);
        }
        for source in shared {
            scan.note_share(local.name.as_str(), &source);
        }
    }
}
