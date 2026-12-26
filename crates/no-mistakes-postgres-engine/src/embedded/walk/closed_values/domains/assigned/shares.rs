//! Sharing relationships the mutation scan collects ahead of the walk: a
//! read inside a nested function walks before sibling declarations after it,
//! so walk-order alias edges cannot answer what a later-declared copy shares.

use super::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Every bare identifier whose object the result of `expression` shares by
/// reference: the one object behind a copied variable, a container's stored
/// property or element, or a conditional or logical operand's selection, at
/// any depth. Scalars copy by value, but an edge for one is harmless — it
/// matters only when a member write targets the name, and a member write on
/// a scalar mutates nothing.
pub(super) fn collect_shared(expression: &Expression<'_>, out: &mut Vec<String>) {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(ident) => out.push(ident.name.to_string()),
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                if let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property {
                    collect_shared(&property.value, out);
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                if let Some(element) = element.as_expression() {
                    collect_shared(element, out);
                }
            }
        }
        Expression::ConditionalExpression(conditional) => {
            collect_shared(&conditional.consequent, out);
            collect_shared(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            collect_shared(&logical.left, out);
            collect_shared(&logical.right, out);
        }
        _ => {}
    }
}

use super::Assigned;
use oxc_ast::ast::{AssignmentExpression, VariableDeclarator};

impl Assigned {
    /// A declaration copy, destructuring share, or container literal records
    /// the sharing its object creates, so a capture inside a nested function
    /// answered before the sibling declarations around its call can still
    /// connect a mutation through a later-declared copy to its source.
    pub(super) fn note_declaration_shares(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some(init) = &declarator.init else { return };
        if let oxc_ast::ast::BindingPattern::BindingIdentifier(local) = &declarator.id {
            let mut shared = Vec::new();
            collect_shared(init, &mut shared);
            for source in shared {
                self.note_share(local.name.as_str(), &source);
            }
            return;
        }
        // Every name a destructuring pattern binds to an identifier-initialized
        // source shares what the source's properties hold.
        if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
            crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
                self.note_share(name, source.name.as_str());
            });
        }
    }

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
        }
    }
}
