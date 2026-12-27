//! Defaulted positions: a default evaluates when the source position is
//! absent, so its own shared sources join whatever the position itself
//! supplies — for declarations, destructuring and parameters alike.

use super::shares::collect_shared;
use super::Assigned;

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
