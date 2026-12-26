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

/// Everything a positional element of an inline array may hold: positions
/// before every spread match exactly; one at or after a spread may hold
/// what any element holds, since the expansion count is unknown.
pub(super) fn positional_sources(array: &ArrayExpression<'_>, index: usize) -> Vec<String> {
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
    shared
}

/// Everything the positions past the named ones of an inline array may
/// hold: exactly those elements without a spread, every element with one,
/// since the expansion count is unknown.
pub(super) fn rest_sources(array: &ArrayExpression<'_>, named: usize) -> Vec<String> {
    let mut shared = Vec::new();
    if has_spread(&array.elements) {
        collect_elements_shared(&array.elements, &mut shared);
    } else {
        let start = named.min(array.elements.len());
        collect_elements_shared(&array.elements[start..], &mut shared);
    }
    shared
}

pub(super) fn note_array_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ArrayPattern<'_>,
    array: &ArrayExpression<'_>,
) {
    // A spread expands to an unknown number of elements, so no position at
    // or after one matches exactly: the name may bind what any element
    // holds. Positions before every spread still match exactly.
    for (index, element) in pattern.elements.iter().enumerate() {
        let Some(binding) = element.as_binding_pattern() else {
            continue;
        };
        let shared = positional_sources(array, index);
        if let Some(local) = super::pattern_shares::defaulted_binding(binding) {
            for source in shared {
                scan.note_share(local, &source);
            }
        } else {
            super::pattern_shares::share_nested_sources(scan, binding, &shared);
        }
    }
    // A rest binding collects the positions past the named ones into a new
    // array whose elements alias what the source holds there — exactly the
    // sharing an element binding records, one position removed.
    let Some(rest) = &pattern.rest else { return };
    let shared = rest_sources(array, pattern.elements.len());
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}
