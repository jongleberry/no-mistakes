//! Inline literal destructuring shares: the object behind `{ inner: copy }
//! = { inner }` is the one behind `inner`, and `[copy] = [options]` the one
//! behind `options`, exactly as the walk-order alias edges record them.

use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::ObjectExpression;
use oxc_ast::ast::ObjectPropertyKind as Property;

/// The name a binding position assigns, through any default layer: the
/// default's own shared sources join through [`note_defaulted_shares`],
/// which covers every position whatever the initializer is.
pub(super) fn defaulted_binding<'p>(
    pattern: &'p oxc_ast::ast::BindingPattern<'_>,
) -> Option<&'p str> {
    use oxc_ast::ast::BindingPattern as Pattern;
    match pattern {
        Pattern::BindingIdentifier(local) => Some(local.name.as_str()),
        Pattern::AssignmentPattern(default) => match &default.left {
            Pattern::BindingIdentifier(local) => Some(local.name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// Every name a default may supply, wherever one nests in the pattern: a
/// defaulted position evaluates its default when the source is absent, so
/// the names under it may hold what the default shares exactly as what the
/// source position does — whatever shape the initializer is.
/// A parameter's sharing: the pattern's defaulted positions, plus the
/// plain initializer form — the argumentless call supplies the default's
/// object to every name the pattern binds.
pub(super) fn note_parameter_shares(
    scan: &mut Assigned,
    param: &oxc_ast::ast::FormalParameter<'_>,
) {
    note_defaulted_shares(scan, &param.pattern);
    let Some(initializer) = &param.initializer else {
        return;
    };
    let mut shared = Vec::new();
    collect_shared(initializer, &mut shared);
    crate::embedded::walk::resolve::for_each_bound_name(&param.pattern, &mut |name| {
        for source in &shared {
            scan.note_share(name, source);
        }
    });
}

pub(super) fn note_defaulted_shares(
    scan: &mut Assigned,
    pattern: &oxc_ast::ast::BindingPattern<'_>,
) {
    use oxc_ast::ast::BindingPattern as Pattern;
    match pattern {
        Pattern::AssignmentPattern(default) => {
            let mut shared = Vec::new();
            collect_shared(&default.right, &mut shared);
            if !shared.is_empty() {
                crate::embedded::walk::resolve::for_each_bound_name(&default.left, &mut |name| {
                    for source in &shared {
                        scan.note_share(name, source);
                    }
                });
            }
            note_defaulted_shares(scan, &default.left);
        }
        Pattern::ObjectPattern(object) => {
            for property in &object.properties {
                note_defaulted_shares(scan, &property.value);
            }
            if let Some(rest) = &object.rest {
                note_defaulted_shares(scan, &rest.argument);
            }
        }
        Pattern::ArrayPattern(array) => {
            for element in &array.elements {
                if let Some(binding) = element.as_binding_pattern() {
                    note_defaulted_shares(scan, binding);
                }
            }
            if let Some(rest) = &array.rest {
                note_defaulted_shares(scan, &rest.argument);
            }
        }
        Pattern::BindingIdentifier(_) => {}
    }
}

/// Everything a keyed position of an inline object may hold: the last
/// direct property of the key supplies the value unless a spread after it
/// overrides it, so the spread's possible sources join exactly as the
/// direct value's do. Without a direct property every spread may supply
/// the key.
pub(super) fn keyed_sources(object: &ObjectExpression<'_>, key: &str) -> Vec<String> {
    let mut shared = Vec::new();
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
    shared
}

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
    for property in &pattern.properties {
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key) else {
            continue;
        };
        let shared = keyed_sources(object, &key);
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
