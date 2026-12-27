//! Inline literal destructuring shares: the object behind `{ inner: copy }
//! = { inner }` is the one behind `inner`, and `[copy] = [options]` the one
//! behind `options`, exactly as the walk-order alias edges record them.

use super::defaulted::defaulted_binding;
use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::ObjectExpression;
use oxc_ast::ast::ObjectPropertyKind as Property;

/// The binding pattern a position nests, through any default layer.
fn nested_pattern<'a, 'p>(
    pattern: &'p oxc_ast::ast::BindingPattern<'a>,
) -> Option<&'p oxc_ast::ast::BindingPattern<'a>> {
    use oxc_ast::ast::BindingPattern as Pattern;
    let inner = match pattern {
        Pattern::AssignmentPattern(default) => &default.left,
        other => other,
    };
    matches!(inner, Pattern::ObjectPattern(_) | Pattern::ArrayPattern(_)).then_some(inner)
}

/// Every name a nested pattern binds may hold whatever its position
/// supplies: exact positions inside it are the subtree's own matching
/// problem, so the whole position's sources join each of them.
pub(super) fn share_nested_sources(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::BindingPattern<'_>,
    shared: &[String],
) {
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(pattern, &mut |name| {
        for source in shared {
            scan.note_share(name, source);
        }
    });
}

/// Everything any value of an inline object may hold: every property's
/// and spread's sources, since which keys survive an exclusion is
/// unproven.
pub(super) fn object_sources(object: &ObjectExpression<'_>) -> Vec<String> {
    let mut shared = Vec::new();
    for candidate in &object.properties {
        match candidate {
            Property::ObjectProperty(candidate) => collect_shared(&candidate.value, &mut shared),
            Property::SpreadProperty(spread) => collect_shared(&spread.argument, &mut shared),
            Property::MethodProperty(_) => {}
        }
    }
    shared
}

pub(super) fn note_object_literal_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    object: &ObjectExpression<'_>,
) {
    let index = super::keyed_index::KeyedIndex::build(object);
    for property in &pattern.properties {
        // A computed key the analysis cannot read may name any property:
        // the position may hold whatever any value of the object holds.
        let shared = match no_mistakes_ts_facts::ast::property_key_name(&property.key) {
            Some(key) => index.sources(&key),
            None => object_sources(object),
        };
        if let Some(local) = defaulted_binding(&property.value) {
            for source in shared {
                scan.note_share(local, &source);
            }
        } else if let Some(nested) = nested_pattern(&property.value) {
            share_nested_sources(scan, nested, &shared);
        }
    }
    // An object rest collects the remaining keys into a new object whose
    // values alias what the source holds: which keys survive is unproven,
    // so every property's and spread's sources may be among them.
    let Some(rest) = &pattern.rest else { return };
    let shared = object_sources(object);
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}
