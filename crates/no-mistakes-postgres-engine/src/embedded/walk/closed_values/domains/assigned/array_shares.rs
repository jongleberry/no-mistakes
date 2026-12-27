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

/// Positional source answers for one array literal: the first spread's
/// position and the union of every element's sources computed once —
/// only when a spread exists — so many bindings over many elements stay
/// linear rather than rescanning the prefix per position.
pub(super) struct ArraySources {
    first_spread: Option<usize>,
    all: Vec<String>,
}

impl ArraySources {
    pub(super) fn build(array: &ArrayExpression<'_>) -> Self {
        let first_spread = array
            .elements
            .iter()
            .position(|element| matches!(element, Element::SpreadElement(_)));
        let mut all = Vec::new();
        if first_spread.is_some() {
            collect_elements_shared(&array.elements, &mut all);
        }
        Self { first_spread, all }
    }

    /// Everything a positional element of an inline array may hold:
    /// positions before every spread match exactly; one at or after a
    /// spread may hold what any element holds, since the expansion count
    /// is unknown.
    pub(super) fn positional(&self, array: &ArrayExpression<'_>, index: usize) -> Vec<String> {
        if self.first_spread.is_some_and(|spread| spread <= index) {
            return self.all.clone();
        }
        let mut shared = Vec::new();
        if let Some(element) = array.elements.get(index) {
            if let Some(value) = element.as_expression() {
                collect_shared(value, &mut shared);
            }
        }
        shared
    }

    /// Everything the positions past the named ones of an inline array
    /// may hold: exactly those elements without a spread, every element
    /// with one, since the expansion count is unknown.
    pub(super) fn rest(&self, array: &ArrayExpression<'_>, named: usize) -> Vec<String> {
        if self.first_spread.is_some() {
            return self.all.clone();
        }
        let mut shared = Vec::new();
        let start = named.min(array.elements.len());
        collect_elements_shared(&array.elements[start..], &mut shared);
        shared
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
    let sources = ArraySources::build(array);
    for (index, element) in pattern.elements.iter().enumerate() {
        let Some(binding) = element.as_binding_pattern() else {
            continue;
        };
        let shared = sources.positional(array, index);
        if let Some(local) = super::defaulted::defaulted_binding(binding) {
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
    let shared = sources.rest(array, pattern.elements.len());
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}
