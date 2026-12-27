//! Assignment-form sharing: what storing through a target connects.

use super::shares::collect_shared;
use super::{unwrap_ts_wrappers, Assigned};
use oxc_ast::ast::{AssignmentExpression, Expression};

impl Assigned {
    /// An assignment copy shares its object exactly as a declaration copy
    /// does, so the scan records the same edge for it.
    pub(super) fn note_assignment_share(&mut self, assign: &AssignmentExpression<'_>) {
        if let Some(oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(local)) =
            assign.left.as_simple_assignment_target()
        {
            let mut shared = Vec::new();
            collect_shared(&assign.right, &mut shared);
            for source in shared {
                self.note_share(local.name.as_str(), &source);
            }
            return;
        }
        // Storing into a member shares the receiver exactly as a copy
        // shares its object: what `box.options = options` stores behind the
        // receiver, a write through the receiver reaches.
        if let Some(member) = assign
            .left
            .as_simple_assignment_target()
            .and_then(super::targets::target_member)
        {
            let mut roots = Vec::new();
            super::root_names::write_root_names(member.object(), &mut roots);
            let mut shared = Vec::new();
            collect_shared(&assign.right, &mut shared);
            for root in roots {
                for source in &shared {
                    self.note_share(&root, source);
                }
            }
        }
        // A destructuring assignment rebinds its names exactly as the
        // declaration form does: every one shares what an identifier
        // source's properties hold.
        if let Expression::Identifier(source) = unwrap_ts_wrappers(&assign.right) {
            // Member targets share exactly as identifier ones do: what
            // `({ options: box.value } = source)` stores behind the
            // receiver, a write through the receiver reaches.
            share_target_names(self, &assign.left, &[source.name.to_string()]);
        }
        if !note_target_literal_shares(self, &assign.left, unwrap_ts_wrappers(&assign.right))
            && !matches!(unwrap_ts_wrappers(&assign.right), Expression::Identifier(_))
        {
            // Whatever else the right side evaluates to, every name the
            // target rebinds may hold what its shared sources hold, exactly
            // as the declaration form's fallback answers.
            let mut shared = Vec::new();
            collect_shared(&assign.right, &mut shared);
            share_target_names(self, &assign.left, &shared);
        }
        super::target_defaults::note_target_defaulted_shares(self, &assign.left);
    }
}

use oxc_ast::ast::{
    ArrayAssignmentTarget, ArrayExpression, AssignmentTarget, AssignmentTargetMaybeDefault,
};

/// An inline container destructured by assignment shares exactly as the
/// declaration form does: the keyed and positional sources connect to the
/// names the target rebinds.
fn note_target_literal_shares(
    scan: &mut Assigned,
    target: &AssignmentTarget<'_>,
    right: &Expression<'_>,
) -> bool {
    match (target, right) {
        (
            AssignmentTarget::ObjectAssignmentTarget(pattern),
            Expression::ObjectExpression(object),
        ) => {
            super::object_targets::note_object_target_shares(scan, pattern, object);
        }
        (AssignmentTarget::ArrayAssignmentTarget(pattern), Expression::ArrayExpression(array)) => {
            note_array_target_shares(scan, pattern, array);
        }
        _ => return false,
    }
    true
}

/// The target a position writes, through any default layer.
pub(super) fn target_through_default<'t>(
    target: &'t AssignmentTargetMaybeDefault<'t>,
) -> Option<&'t AssignmentTarget<'t>> {
    match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
            Some(&default.binding)
        }
        _ => target.as_assignment_target(),
    }
}

/// The target a position writes, through any default layer, when it is a
/// plain identifier.
pub(super) fn target_identifier<'t>(
    target: &'t AssignmentTargetMaybeDefault<'_>,
) -> Option<&'t str> {
    use oxc_ast::ast::SimpleAssignmentTarget as Simple;
    let binding = match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => &default.binding,
        _ => target.as_assignment_target()?,
    };
    match binding.as_simple_assignment_target() {
        Some(Simple::AssignmentTargetIdentifier(local)) => Some(local.name.as_str()),
        _ => None,
    }
}

/// Every name a target rebinds shares the sources, when there are any.
pub(super) fn share_target_names(
    scan: &mut Assigned,
    target: &AssignmentTarget<'_>,
    shared: &[String],
) {
    if shared.is_empty() {
        return;
    }
    crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name(
        target,
        &mut |name| {
            for source in shared {
                scan.note_share(name, source);
            }
        },
    );
    super::member_targets::note_member_target_shares(scan, target, shared);
}

fn note_array_target_shares(
    scan: &mut Assigned,
    pattern: &ArrayAssignmentTarget<'_>,
    array: &ArrayExpression<'_>,
) {
    let sources = super::array_shares::ArraySources::build(array);
    for (index, element) in pattern.elements.iter().enumerate() {
        let Some(element) = element.as_assignment_target_maybe_default() else {
            continue;
        };
        let shared = sources.positional(array, index);
        if let Some(local) = target_identifier(element) {
            for source in shared {
                scan.note_share(local, &source);
            }
        } else if let Some(target) = target_through_default(element) {
            share_target_names(scan, target, &shared);
        }
    }
    let Some(rest) = &pattern.rest else { return };
    let shared = sources.rest(array, pattern.elements.len());
    share_target_names(scan, &rest.target, &shared);
}
