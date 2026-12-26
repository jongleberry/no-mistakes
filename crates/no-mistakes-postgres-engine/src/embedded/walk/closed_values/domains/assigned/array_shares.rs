//! Inline array destructuring shares: `[copy] = [options]` shares the one
//! object behind `options` positionally, exactly as the object form does by
//! key.

use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::ArrayExpression;
use oxc_ast::ast::ArrayExpressionElement as Element;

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
        let Some(local) = element
            .as_binding_pattern()
            .and_then(super::pattern_shares::defaulted_binding)
        else {
            continue;
        };
        let mut shared = Vec::new();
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
