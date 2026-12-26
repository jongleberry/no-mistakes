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
            super::targets::write_root_names(member.object(), &mut roots);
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
            crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name(
                &assign.left,
                &mut |name| self.note_share(name, source.name.as_str()),
            );
        }
    }
}
