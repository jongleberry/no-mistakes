//! For-of iteration shares: the binding receives the iterable's elements
//! one at a time, so every name it binds may hold what the iterable's
//! shared sources hold.

use super::shares::collect_shared;
use super::Assigned;
use oxc_ast::ast::{Expression, VariableDeclarator};

impl Assigned {
    /// A for-of binding receives the iterable's elements one at a time, so
    /// every name it binds may hold what the iterable's shared sources
    /// hold. A head declaration lands in the loop's own scope, which the
    /// walk enters only inside it: its sources wait in the slot for the
    /// declaration to consume exactly as it binds.
    pub(in crate::embedded::walk) fn note_iterable_shares(
        &mut self,
        left: &oxc_ast::ast::ForStatementLeft<'_>,
        right: &Expression<'_>,
    ) {
        use oxc_ast::ast::ForStatementLeft;
        let mut shared = Vec::new();
        collect_shared(right, &mut shared);
        if shared.is_empty() {
            return;
        }
        if let ForStatementLeft::VariableDeclaration(_) = left {
            self.iterable_shares = Some(shared);
            return;
        }
        if let Some(target) = left.as_assignment_target() {
            crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name(
                target,
                &mut |name| {
                    for source in &shared {
                        self.note_share(name, source);
                    }
                },
            );
            // A member target stores the element into its receiver exactly
            // as a destructuring assignment does, so the receiver roots
            // share what the iterable holds too.
            super::member_targets::note_member_target_shares(self, target, &shared);
        }
    }

    /// The for-of head declaration consumes the iterable's element sources
    /// exactly as it binds: the names land in the loop's own scope, so the
    /// edge resolves where the walk's writes do.
    pub(super) fn note_iterable_declaration(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some(shared) = self.iterable_shares.take() else {
            return;
        };
        crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
            for source in &shared {
                self.note_share(name, source);
            }
        });
    }
}
